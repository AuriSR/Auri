/* What is done with the objects a program gives of its own, and the deepest
 * one where the focus is or at a point (access_msaa.c keeps them). */
#define COBJMACROS
#include "access.h"
#include "access_ia2.h"
#include "access_uia.h"

#define MOST_DEPTH 16

static VARIANT self_of(LONG child) {
	VARIANT v;
	VariantInit(&v);
	V_VT(&v) = VT_I4, V_I4(&v) = child;
	return v;
}

/* The deepest object `step` leads to from the window's own, down: where the focus is, or what is at a point. */
static int descend(HWND w, HRESULT (*step)(IAccessible *, const POINT *, VARIANT *), const POINT *at, access_object *out) {
	LONG child;
	IAccessible *acc = access_msaa_acc((access_object){w, 0}, &child);
	if (!acc) {
		return 0;
	}
	*out = (access_object){w, 0};
	for (int depth = 0; depth < MOST_DEPTH; depth++) {
		VARIANT v;
		VariantInit(&v);
		if (step(acc, at, &v) != S_OK) {
			VariantClear(&v);
			break;
		}
		IAccessible *inside = NULL;
		if (V_VT(&v) == VT_DISPATCH && V_DISPATCH(&v) && SUCCEEDED(IDispatch_QueryInterface(V_DISPATCH(&v), &IID_IAccessible, (void **)&inside)) && inside) {
			*out = access_msaa_told(w, inside, CHILDID_SELF);
			IAccessible_Release(acc);
			acc = inside;
			VariantClear(&v);
			continue;
		}
		if (V_VT(&v) == VT_I4) {
			*out = access_msaa_told(w, acc, V_I4(&v));
		}
		VariantClear(&v);
		break;
	}
	IAccessible_Release(acc);
	return 1;
}

static HRESULT focus_step(IAccessible *acc, const POINT *at, VARIANT *v) {
	(void)at;
	return IAccessible_get_accFocus(acc, v);
}

static HRESULT point_step(IAccessible *acc, const POINT *at, VARIANT *v) {
	return IAccessible_accHitTest(acc, at->x, at->y, v);
}

int access_msaa_focus(HWND w, access_object *out) {
	return descend(w, focus_step, NULL, out);
}

/* The deepest object at a point of the screen. */
int access_msaa_at(HWND w, LONG x, LONG y, access_object *out) {
	POINT at = {x, y};
	return descend(w, point_step, &at, out);
}

/* A default action done on a thread of its own: the program may do it before it answers (a button whose action
 * opens a dialog and waits for it), which would hold the reading of every program meanwhile. Shared by the two
 * threads, freed by the last. */
typedef struct {
	volatile LONG refs, done;
	IStream *stream;
	LONG child;
} action;

static void action_release(action *a) {
	if (!InterlockedDecrement(&a->refs)) {
		free(a);
	}
}

static DWORD WINAPI action_thread(void *given) {
	action *a = given;
	CoInitializeEx(NULL, COINIT_MULTITHREADED);
	IAccessible *acc = NULL;
	if (SUCCEEDED(CoGetInterfaceAndReleaseStream(a->stream, &IID_IAccessible, (void **)&acc)) && acc) {
		InterlockedExchange(&a->done, IAccessible_accDoDefaultAction(acc, self_of(a->child)) == S_OK ? 1 : 0);
		IAccessible_Release(acc);
	} else {
		InterlockedExchange(&a->done, 0);
	}
	CoUninitialize();
	action_release(a);
	return 0;
}

int access_msaa_activate(access_object o) {
	LONG child;
	IAccessible *acc = access_msaa_acc(o, &child);
	if (!acc) {
		return 0;
	}
	action *a = calloc(1, sizeof(*a));
	HANDLE thread = NULL;
	if (a && SUCCEEDED(CoMarshalInterThreadInterfaceInStream(&IID_IAccessible, (IUnknown *)acc, &a->stream))) {
		a->refs = 2, a->done = -1, a->child = child;
		thread = CreateThread(NULL, 0, action_thread, a, 0, NULL);
		if (!thread) {
			IStream_Release(a->stream);
			a->refs = 1;
		}
	}
	IAccessible_Release(acc);
	if (!thread) {
		free(a);
		return 0;
	}
	/* Still being done once the program has had its time to answer: it is being done. */
	WaitForSingleObject(thread, ACCESS_ANSWER_MS);
	CloseHandle(thread);
	LONG done = InterlockedCompareExchange(&a->done, 0, 0);
	action_release(a);
	return done != 0;
}

int access_msaa_grab_focus(access_object o) {
	LONG child;
	IAccessible *acc = access_msaa_acc(o, &child);
	int done = acc && SUCCEEDED(IAccessible_accSelect(acc, SELFLAG_TAKEFOCUS | SELFLAG_TAKESELECTION, self_of(child)));
	if (acc) {
		IAccessible_Release(acc);
	}
	return done;
}

int access_msaa_area(access_object o, RECT *out) {
	LONG child, left, top, width, height;
	IAccessible *acc = access_msaa_acc(o, &child);
	if (!acc) {
		return 0;
	}
	int done = IAccessible_accLocation(acc, &left, &top, &width, &height, self_of(child)) == S_OK;
	IAccessible_Release(acc);
	if (done) {
		*out = (RECT){left, top, left + width, top + height};
	}
	return done;
}


/* Of an object of UI Automation's, which Wine tells no change of (access_uia.c): what it is as a number, its states
 * and value folded, which the focus being looked at again compares (access_poll.c); -1 of any other. */
int64_t access_msaa_watched(access_object o) {
	LONG child;
	IAccessible *acc = access_msaa_acc(o, &child);
	if (!acc) {
		return -1;
	}
	int64_t seen = -1;
	if (access_uia_element(acc)) {
		VARIANT self = self_of(child), state, role;
		BSTR value = NULL;
		uint32_t folded = 2166136261u;
		VariantInit(&state);
		VariantInit(&role);
		/* An edit's value is its text, whose changes are told as such (access_poll.c). */
		int is_text = IAccessible_get_accRole(acc, self, &role) == S_OK && V_VT(&role) == VT_I4 && V_I4(&role) == ROLE_SYSTEM_TEXT;
		if (IAccessible_get_accState(acc, self, &state) == S_OK && V_VT(&state) == VT_I4) {
			folded = (folded ^ (uint32_t)V_I4(&state)) * 16777619u;
		}
		if (!is_text && IAccessible_get_accValue(acc, self, &value) == S_OK && value) {
			for (const wchar_t *c = value; *c; c++) {
				folded = (folded ^ *c) * 16777619u;
			}
		}
		SysFreeString(value);
		VariantClear(&state);
		seen = folded;
	}
	IAccessible_Release(acc);
	return seen;
}

/* Of an object of UI Automation's whose element has the text pattern: its text, selection and caret, asked of the
 * program; its caret put. */
int access_msaa_text(access_object o, wchar_t *out, int room, uint32_t *start, uint32_t *end, uint32_t *caret) {
	LONG child;
	IAccessible *acc = access_msaa_acc(o, &child);
	IUIAutomationElement *e = child == CHILDID_SELF ? access_uia_element(acc) : NULL;
	int done = e && access_uia_text_of(o.window, e, out, room, start, end, caret);
	if (acc) {
		IAccessible_Release(acc);
	}
	return done;
}

int access_msaa_put_caret(access_object o, int32_t offset) {
	LONG child;
	IAccessible *acc = access_msaa_acc(o, &child);
	IUIAutomationElement *e = child == CHILDID_SELF ? access_uia_element(acc) : NULL;
	int done = e && access_uia_put_caret(o.window, e, offset);
	if (acc) {
		IAccessible_Release(acc);
	}
	return done;
}

/* The text of an object of UI Automation's that has no text of its own, an edit's value (as NVDA reads an edit field
 * without UI Automation's text): false of any other object. */
int access_msaa_value_text(access_object o, wchar_t *out, int room) {
	LONG child;
	IAccessible *acc = access_msaa_acc(o, &child);
	if (!acc) {
		return 0;
	}
	BSTR value = NULL;
	VARIANT role;
	VariantInit(&role);
	int done = access_uia_element(acc) && IAccessible_get_accRole(acc, self_of(child), &role) == S_OK && V_VT(&role) == VT_I4 &&
		V_I4(&role) == ROLE_SYSTEM_TEXT;
	if (done) {
		out[0] = 0;
		if (IAccessible_get_accValue(acc, self_of(child), &value) == S_OK && value) {
			wcsncpy(out, value, (size_t)room - 1);
			out[room - 1] = 0;
		}
	}
	SysFreeString(value);
	IAccessible_Release(acc);
	return done;
}

int access_msaa_parent(access_object o, access_object *out) {
	LONG child;
	IAccessible *acc = o.item ? access_msaa_acc(o, &child) : NULL;
	if (!acc) {
		return 0;
	}
	IDispatch *up = NULL;
	IAccessible *parent = NULL;
	if (child != CHILDID_SELF) {
		*out = access_msaa_told(o.window, acc, CHILDID_SELF);
	} else if (IAccessible_get_accParent(acc, &up) != S_OK || !up) {
		*out = (access_object){o.window, 0};
	} else if (SUCCEEDED(IDispatch_QueryInterface(up, &IID_IAccessible, (void **)&parent)) && parent) {
		/* Windows' object of the window (above the client area's) is the window too: one of another window, or of
		 * this one's window or client area. Some programs (Qt before 5.15) give every object the top-level window,
		 * a group box among them, which is an object of its own. */
		IOleWindow *ole = NULL;
		HWND of = NULL;
		if (SUCCEEDED(IAccessible_QueryInterface(parent, &IID_IOleWindow, (void **)&ole)) && ole) {
			IOleWindow_GetWindow(ole, &of);
			IOleWindow_Release(ole);
		}
		if (of == o.window) {
			VARIANT self, role;
			VariantInit(&self), VariantInit(&role);
			V_VT(&self) = VT_I4, V_I4(&self) = CHILDID_SELF;
			int windows = IAccessible_get_accRole(parent, self, &role) == S_OK && V_VT(&role) == VT_I4 &&
				(V_I4(&role) == ROLE_SYSTEM_WINDOW || V_I4(&role) == ROLE_SYSTEM_CLIENT);
			VariantClear(&role);
			of = windows ? of : NULL;
		}
		*out = of ? (access_object){of, 0} : access_msaa_told(o.window, parent, CHILDID_SELF);
		IAccessible_Release(parent);
	} else {
		*out = (access_object){o.window, 0};
	}
	if (up) {
		IDispatch_Release(up);
	}
	IAccessible_Release(acc);
	return 1;
}
