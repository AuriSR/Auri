/* What UI Automation says happens in the windows that give its elements
 * alone (access_uia.c): the focus moving among them, and their live
 * regions changing. Its handlers are called on the access thread while it
 * waits for messages, also while it waits on a program it asked something:
 * what they hear is queued, and dealt with as WinEvents are, after. What
 * changes in an element (Wine's UI Automation tells another process no
 * property's change) is seen by the focus being looked at again
 * (access_poll.c). */
#define COBJMACROS
#include "access.h"
#include "access_ia2.h"
#include "access_uia.h"

#include <string.h>

#define QUEUE 32
#define MOST_WINDOWS 16

typedef struct {
	int live;
	IUIAutomationElement *element;
} heard_event;

static heard_event g_heard[QUEUE];
static int g_heard_count;

/* The windows whose live regions are listened to, by their root element. */
static struct {
	HWND window;
	IUIAutomationElement *root;
} g_listened[MOST_WINDOWS];

static int g_focus_heard;

static void hear(int live, IUIAutomationElement *e) {
	/* The oldest let go of once out of the queue: letting go of an element of another process calls it, and
	 * another event may come in meanwhile (this thread's calls let them in), to find the queue as it is. */
	while (g_heard_count >= QUEUE) {
		IUIAutomationElement *oldest = g_heard[0].element;
		memmove(g_heard, g_heard + 1, sizeof(heard_event) * (QUEUE - 1));
		g_heard_count--;
		IUIAutomationElement_Release(oldest);
	}
	IUIAutomationElement_AddRef(e);
	g_heard[g_heard_count++] = (heard_event){live, e};
}

static ULONG STDMETHODCALLTYPE one(void *self) {
	(void)self;
	return 1;
}

static HRESULT STDMETHODCALLTYPE focus_query(IUIAutomationFocusChangedEventHandler *self, REFIID iid, void **out) {
	if (IsEqualIID(iid, &IID_IUnknown) || IsEqualIID(iid, &IID_IUIAutomationFocusChangedEventHandler)) {
		*out = self;
		return S_OK;
	}
	*out = NULL;
	return E_NOINTERFACE;
}

static HRESULT STDMETHODCALLTYPE focus_changed(IUIAutomationFocusChangedEventHandler *self, IUIAutomationElement *sender) {
	(void)self;
	if (sender) {
		hear(0, sender);
	}
	return S_OK;
}

static IUIAutomationFocusChangedEventHandlerVtbl g_focus_vtbl = {focus_query, (void *)one, (void *)one, focus_changed};
static IUIAutomationFocusChangedEventHandler g_focus = {&g_focus_vtbl};

static HRESULT STDMETHODCALLTYPE event_query(IUIAutomationEventHandler *self, REFIID iid, void **out) {
	if (IsEqualIID(iid, &IID_IUnknown) || IsEqualIID(iid, &IID_IUIAutomationEventHandler)) {
		*out = self;
		return S_OK;
	}
	*out = NULL;
	return E_NOINTERFACE;
}

static HRESULT STDMETHODCALLTYPE event_heard(IUIAutomationEventHandler *self, IUIAutomationElement *sender, EVENTID id) {
	(void)self;
	if (sender && id == UIA_LiveRegionChangedEventId) {
		hear(1, sender);
	}
	return S_OK;
}

static IUIAutomationEventHandlerVtbl g_live_vtbl = {event_query, (void *)one, (void *)one, event_heard};
static IUIAutomationEventHandler g_live = {&g_live_vtbl};

static void stop_listening(IUIAutomation *uia, int at) {
	if (uia && g_listened[at].root) {
		IUIAutomation_RemoveAutomationEventHandler(uia, UIA_LiveRegionChangedEventId, g_listened[at].root, &g_live);
	}
	if (g_listened[at].root) {
		IUIAutomationElement_Release(g_listened[at].root);
	}
	g_listened[at].window = NULL, g_listened[at].root = NULL;
}

void access_uia_listen(IUIAutomation *uia, HWND w, IUIAutomationElement *root) {
	if (!g_focus_heard) {
		g_focus_heard = SUCCEEDED(IUIAutomation_AddFocusChangedEventHandler(uia, NULL, &g_focus));
	}
	int free_at = -1;
	for (int i = 0; i < MOST_WINDOWS; i++) {
		if (g_listened[i].window && !IsWindow(g_listened[i].window)) {
			stop_listening(uia, i);
		}
		if (g_listened[i].window == w) {
			return;
		}
		if (!g_listened[i].window && free_at < 0) {
			free_at = i;
		}
	}
	if (free_at >= 0 && SUCCEEDED(IUIAutomation_AddAutomationEventHandler(uia, UIA_LiveRegionChangedEventId, root, TreeScope_Subtree, NULL, &g_live))) {
		g_listened[free_at].window = w, g_listened[free_at].root = root;
		IUIAutomationElement_AddRef(root);
	}
}

void access_uia_deaf(IUIAutomation *uia) {
	if (uia && g_focus_heard) {
		IUIAutomation_RemoveFocusChangedEventHandler(uia, &g_focus);
	}
	g_focus_heard = 0;
	for (int i = 0; i < MOST_WINDOWS; i++) {
		stop_listening(uia, i);
	}
	for (int i = 0; i < g_heard_count; i++) {
		IUIAutomationElement_Release(g_heard[i].element);
	}
	g_heard_count = 0;
}

/* The window of the element, when it is one whose elements are read through UI Automation and a program's. */
static HWND window_given(IUIAutomationElement *e) {
	HWND w = access_uia_window_of(e);
	return w && access_is_program_window(w) && access_msaa_is_uia(w) ? w : NULL;
}

static void focus_moved(IUIAutomationElement *e) {
	HWND w = window_given(e);
	/* Focus in a window not in front is not the user's (Wine tells its own windows' focus so too). */
	if (!w || GetAncestor(w, GA_ROOTOWNER) != GetAncestor(GetForegroundWindow(), GA_ROOTOWNER)) {
		return;
	}
	IAccessible *acc = access_uia_object(e, w);
	if (acc) {
		access_tell_focus(access_msaa_told(w, acc, CHILDID_SELF));
		IAccessible_Release(acc);
	}
}

/* A live region changed: its name said, as NVDA says it; at once when it is assertive. */
static void live_changed(IUIAutomationElement *e) {
	HWND w = window_given(e);
	BSTR name = NULL;
	if (!w || FAILED(IUIAutomationElement_get_CurrentName(e, &name)) || !name || !name[0]) {
		SysFreeString(name);
		return;
	}
	VARIANT setting;
	int assertive = access_uia_property(e, UIA_LiveSettingPropertyId, &setting) && V_VT(&setting) == VT_I4 && V_I4(&setting) == Assertive;
	VariantClear(&setting);
	IAccessible *acc = access_uia_object(e, w);
	if (acc) {
		access_tell_live(access_msaa_told(w, acc, CHILDID_SELF), name, assertive);
		IAccessible_Release(acc);
	}
	SysFreeString(name);
}

void access_uia_deal_with_heard(void) {
	/* What is dealt with may be heard more of: taken out one at a time. */
	for (int rounds = 0; g_heard_count > 0 && rounds < QUEUE; rounds++) {
		heard_event h = g_heard[0];
		memmove(g_heard, g_heard + 1, sizeof(heard_event) * (size_t)(g_heard_count - 1));
		g_heard_count--;
		if (h.live) {
			live_changed(h.element);
		} else {
			focus_moved(h.element);
		}
		IUIAutomationElement_Release(h.element);
	}
}
