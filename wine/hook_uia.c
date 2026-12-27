/* The hook library's answers about elements of UI Automation's (uia_ask.h),
 * given on the window's own thread, of the program's own objects.
 *
 * The window's root object is had of the program as UI Automation has it:
 * the window is sent WM_GETOBJECT for UiaRootObjectId, and gives its root
 * to UiaReturnRawElementProvider, which for that moment, on this thread,
 * is made to keep it (another thread asking then has no answer, and asks
 * again; another thread of the program calling it then has its own answer
 * of it once it is the function again: hook_patch.c). The element asked about is found below it by its runtime id. */
#define COBJMACROS
#include <windows.h>
#include <ole2.h>
#include <uiautomation.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "doc_html.h"
#include "uia_ask.h"

/* hook_text.c */
int hook_uia_text(IRawElementProviderSimple *e, uia_ask *ask);
int hook_uia_put_caret(IRawElementProviderSimple *e, int32_t at);
/* hook_patch.c */
void *patch_lend(const char *name, void *to, BYTE *saved);
void patch_give_back(void *at, const BYTE *saved);
int patch_wait(void);
void patch_called(void);

/* Windows whose roots are kept; elements found that are kept, as the same one is asked about again and again
 * while it has the focus; elements looked at, at most, to find one. */
#define ROOTS 8
#define FOUND 8
#define MOST_LOOKED_AT 20000
#define MOST_DEPTH 64
/* The first numbers of an element's runtime id as UI Automation's clients have it, before the element's own. */
#define CLIENT_PREFIX 3
/* What a runtime id made of a window's handle starts with. */
#define UIA_WINDOW_ID 42

static struct {
	HWND window;
	IRawElementProviderSimple *root;
} g_roots[ROOTS];
static int g_next_root;

static struct {
	HWND window;
	IRawElementProviderFragment *element;
} g_found[FOUND];
static int g_next_found;

static DWORD g_keeping;
static IRawElementProviderSimple *g_kept;
/* Answers come on each window's own thread: the kept roots and elements are shared under this lock (held for no
 * call into the program). */
static SRWLOCK g_cache = SRWLOCK_INIT;
/* UiaReturnRawElementProvider as it is, called by another thread while it leads to keep_root. */
static LRESULT(WINAPI *g_returner)(HWND, WPARAM, LPARAM, IRawElementProviderSimple *);

static LRESULT WINAPI keep_root(HWND w, WPARAM wp, LPARAM lp, IRawElementProviderSimple *given) {
	if (GetCurrentThreadId() != g_keeping) {
		/* Another thread of the program, in that moment: it has the function's own answer once it is the function
		 * again. */
		LRESULT answer = 0;
		if (patch_wait()) {
			answer = g_returner(w, wp, lp, given);
			patch_called();
		}
		return answer;
	}
	if (lp == UiaRootObjectId && given && !g_kept) {
		g_kept = given;
		IRawElementProviderSimple_AddRef(given);
	}
	return 0;
}

/* The window's root object, had of it as it gives it to UiaReturnRawElementProvider. */
static IRawElementProviderSimple *root_given(HWND w) {
	BYTE saved[16];
	/* Another thread has it changed or calls it now: no answer, asked again. */
	void *at = patch_lend("UiaReturnRawElementProvider", (void *)keep_root, saved);
	if (!at) {
		return NULL;
	}
	g_returner = (LRESULT(WINAPI *)(HWND, WPARAM, LPARAM, IRawElementProviderSimple *))at;
	g_keeping = GetCurrentThreadId(), g_kept = NULL;
	SendMessageW(w, WM_GETOBJECT, 0, (LPARAM)UiaRootObjectId);
	g_keeping = 0;
	IRawElementProviderSimple *root = g_kept;
	g_kept = NULL;
	patch_give_back(at, saved);
	return root;
}

/* The window's root, held for the caller. Those let go of are released once the lock is not held: letting go may
 * call into the program, which may answer another question meanwhile. */
static IRawElementProviderSimple *root_of(HWND w) {
	IUnknown *gone[ROOTS + FOUND + 1];
	int n = 0;
	IRawElementProviderSimple *root = NULL;
	AcquireSRWLockExclusive(&g_cache);
	for (int i = 0; i < ROOTS; i++) {
		if (g_roots[i].root && !IsWindow(g_roots[i].window)) {
			gone[n++] = (IUnknown *)g_roots[i].root;
			g_roots[i].window = NULL, g_roots[i].root = NULL;
		}
		if (i < FOUND && g_found[i].element && !IsWindow(g_found[i].window)) {
			gone[n++] = (IUnknown *)g_found[i].element;
			g_found[i].window = NULL, g_found[i].element = NULL;
		}
		if (!root && g_roots[i].root && g_roots[i].window == w) {
			root = g_roots[i].root;
			IRawElementProviderSimple_AddRef(root);
		}
	}
	ReleaseSRWLockExclusive(&g_cache);
	if (!root && (root = root_given(w))) {
		/* Kept, and held for the caller too. */
		IRawElementProviderSimple_AddRef(root);
		AcquireSRWLockExclusive(&g_cache);
		if (g_roots[g_next_root].root) {
			gone[n++] = (IUnknown *)g_roots[g_next_root].root;
		}
		g_roots[g_next_root].window = w, g_roots[g_next_root].root = root;
		g_next_root = (g_next_root + 1) % ROOTS;
		ReleaseSRWLockExclusive(&g_cache);
	}
	while (n > 0) {
		IUnknown *let_go = gone[--n];
		IUnknown_Release(let_go);
	}
	return root;
}

/* Whether the fragment is the element asked about: its own runtime id is what follows the client's prefix (or,
 * not one appended to its window's, the whole of it). */
static int is_asked(IRawElementProviderFragment *f, const uia_ask *ask) {
	SAFEARRAY *id = NULL;
	if (FAILED(IRawElementProviderFragment_GetRuntimeId(f, &id)) || !id) {
		return 0;
	}
	LONG low = 0, high = -1;
	int *numbers = NULL, same = 0;
	if (SUCCEEDED(SafeArrayGetLBound(id, 1, &low)) && SUCCEEDED(SafeArrayGetUBound(id, 1, &high)) && SUCCEEDED(SafeArrayAccessData(id, (void **)&numbers))) {
		LONG n = high - low + 1;
		if (n > 0 && numbers[0] == UiaAppendRuntimeId) {
			same = ask->id_length == (uint32_t)(CLIENT_PREFIX + n - 1) && !memcmp(ask->id + CLIENT_PREFIX, numbers + 1, (size_t)(n - 1) * sizeof(int));
		} else {
			same = n > 0 && ask->id_length == (uint32_t)n && !memcmp(ask->id, numbers, (size_t)n * sizeof(int));
		}
		SafeArrayUnaccessData(id);
	}
	SafeArrayDestroy(id);
	return same;
}

/* The element asked about, at or below `f`, held for the caller. */
static IRawElementProviderFragment *find(IRawElementProviderFragment *f, const uia_ask *ask, int depth, int *looked_at) {
	if (++*looked_at > MOST_LOOKED_AT || depth > MOST_DEPTH) {
		return NULL;
	}
	if (is_asked(f, ask)) {
		IRawElementProviderFragment_AddRef(f);
		return f;
	}
	IRawElementProviderFragment *child = NULL, *found = NULL;
	if (FAILED(IRawElementProviderFragment_Navigate(f, NavigateDirection_FirstChild, &child))) {
		child = NULL;
	}
	while (child && !found) {
		found = find(child, ask, depth + 1, looked_at);
		IRawElementProviderFragment *next = NULL;
		if (found || FAILED(IRawElementProviderFragment_Navigate(child, NavigateDirection_NextSibling, &next))) {
			next = NULL;
		}
		IRawElementProviderFragment_Release(child);
		child = next;
	}
	if (child) {
		IRawElementProviderFragment_Release(child);
	}
	return found;
}

/* The element asked about, held for the caller: the root itself when the id is its window's alone. */
static IRawElementProviderSimple *element_asked(HWND w, const uia_ask *ask) {
	IRawElementProviderSimple *root = root_of(w), *element = NULL;
	if (!root) {
		return NULL;
	}
	/* The window's own id ([42, the window]), or none: the root. An element of a short id of its own is looked for. */
	if (ask->id_length == 0 || (ask->id_length == 2 && ask->id[0] == UIA_WINDOW_ID && ask->id[1] == (int32_t)(intptr_t)w)) {
		return root;
	}
	IRawElementProviderFragment *top = NULL, *found = NULL, *kept[FOUND] = {0};
	int looked_at = 0;
	/* Those kept are held while looked at, outside the lock. */
	AcquireSRWLockExclusive(&g_cache);
	for (int i = 0; i < FOUND; i++) {
		if (g_found[i].element && g_found[i].window == w) {
			kept[i] = g_found[i].element;
			IRawElementProviderFragment_AddRef(kept[i]);
		}
	}
	ReleaseSRWLockExclusive(&g_cache);
	for (int i = 0; i < FOUND; i++) {
		if (kept[i] && !found && is_asked(kept[i], ask)) {
			found = kept[i];
			IRawElementProviderFragment_AddRef(found);
		}
		if (kept[i]) {
			IRawElementProviderFragment_Release(kept[i]);
		}
	}
	if (!found && SUCCEEDED(IRawElementProviderSimple_QueryInterface(root, &IID_IRawElementProviderFragment, (void **)&top)) && top) {
		found = find(top, ask, 0, &looked_at);
		IRawElementProviderFragment_Release(top);
		if (found) {
			IRawElementProviderFragment *gone = NULL;
			IRawElementProviderFragment_AddRef(found);
			AcquireSRWLockExclusive(&g_cache);
			gone = g_found[g_next_found].element;
			g_found[g_next_found].window = w, g_found[g_next_found].element = found;
			g_next_found = (g_next_found + 1) % FOUND;
			ReleaseSRWLockExclusive(&g_cache);
			if (gone) {
				IRawElementProviderFragment_Release(gone);
			}
		}
	}
	if (found) {
		if (FAILED(IRawElementProviderFragment_QueryInterface(found, &IID_IRawElementProviderSimple, (void **)&element))) {
			element = NULL;
		}
		IRawElementProviderFragment_Release(found);
	}
	IRawElementProviderSimple_Release(root);
	return element;
}

static void *pattern(IRawElementProviderSimple *e, PATTERNID id, REFIID iid) {
	IUnknown *p = NULL;
	void *out = NULL;
	if (SUCCEEDED(IRawElementProviderSimple_GetPatternProvider(e, id, &p)) && p) {
		if (FAILED(IUnknown_QueryInterface(p, iid, &out))) {
			out = NULL;
		}
		IUnknown_Release(p);
	}
	return out;
}

static void facts(IRawElementProviderSimple *e, uia_ask *ask) {
	ask->has = 0, ask->text[0] = 0;
	IValueProvider *v = pattern(e, UIA_ValuePatternId, &IID_IValueProvider);
	if (v) {
		BSTR text = NULL;
		BOOL read_only = FALSE;
		ask->has |= UIA_HAS_VALUE;
		if (SUCCEEDED(IValueProvider_get_Value(v, &text)) && text) {
			lstrcpynW(ask->text, text, UIA_ASK_MOST_TEXT);
		}
		SysFreeString(text);
		ask->has |= SUCCEEDED(IValueProvider_get_IsReadOnly(v, &read_only)) && read_only ? UIA_IS_READ_ONLY : 0;
		IValueProvider_Release(v);
	}
	IToggleProvider *t = pattern(e, UIA_TogglePatternId, &IID_IToggleProvider);
	if (t) {
		enum ToggleState state = ToggleState_Off;
		ask->has |= UIA_HAS_TOGGLE;
		ask->toggle = SUCCEEDED(IToggleProvider_get_ToggleState(t, &state)) ? (int32_t)state : ToggleState_Off;
		IToggleProvider_Release(t);
	}
	IExpandCollapseProvider *x = pattern(e, UIA_ExpandCollapsePatternId, &IID_IExpandCollapseProvider);
	if (x) {
		enum ExpandCollapseState state = ExpandCollapseState_LeafNode;
		ask->has |= UIA_HAS_EXPAND;
		ask->expand = SUCCEEDED(IExpandCollapseProvider_get_ExpandCollapseState(x, &state)) ? (int32_t)state : ExpandCollapseState_LeafNode;
		IExpandCollapseProvider_Release(x);
	}
	ISelectionItemProvider *s = pattern(e, UIA_SelectionItemPatternId, &IID_ISelectionItemProvider);
	if (s) {
		BOOL selected = FALSE;
		ask->has |= UIA_HAS_SELECTION_ITEM;
		ask->has |= SUCCEEDED(ISelectionItemProvider_get_IsSelected(s, &selected)) && selected ? UIA_IS_SELECTED : 0;
		ISelectionItemProvider_Release(s);
	}
	IRangeValueProvider *r = pattern(e, UIA_RangeValuePatternId, &IID_IRangeValueProvider);
	if (r) {
		double now = 0;
		if (SUCCEEDED(IRangeValueProvider_get_Value(r, &now))) {
			ask->has |= UIA_HAS_RANGE;
			ask->range = now;
		}
		IRangeValueProvider_Release(r);
	}
	IInvokeProvider *i = pattern(e, UIA_InvokePatternId, &IID_IInvokeProvider);
	if (i) {
		ask->has |= UIA_HAS_INVOKE;
		IInvokeProvider_Release(i);
	}
}

/* Its default action: the first of Invoke, Toggle, ExpandCollapse and SelectionItem it has. */
/* Done as its pattern does it. Invoked, it is answered first (`invoking`): what the program does then (a dialog
 * opened, and waited for) is its own, and the host does not wait for it. */
static int act(IRawElementProviderSimple *e, void (*invoking)(int there, void *context), void *context) {
	IInvokeProvider *i = pattern(e, UIA_InvokePatternId, &IID_IInvokeProvider);
	if (i) {
		invoking(1, context);
		HRESULT hr = IInvokeProvider_Invoke(i);
		IInvokeProvider_Release(i);
		return SUCCEEDED(hr);
	}
	IToggleProvider *t = pattern(e, UIA_TogglePatternId, &IID_IToggleProvider);
	if (t) {
		HRESULT hr = IToggleProvider_Toggle(t);
		IToggleProvider_Release(t);
		return SUCCEEDED(hr);
	}
	IExpandCollapseProvider *x = pattern(e, UIA_ExpandCollapsePatternId, &IID_IExpandCollapseProvider);
	if (x) {
		enum ExpandCollapseState state = ExpandCollapseState_LeafNode;
		IExpandCollapseProvider_get_ExpandCollapseState(x, &state);
		HRESULT hr = state == ExpandCollapseState_Expanded ? IExpandCollapseProvider_Collapse(x) : IExpandCollapseProvider_Expand(x);
		IExpandCollapseProvider_Release(x);
		return SUCCEEDED(hr);
	}
	ISelectionItemProvider *s = pattern(e, UIA_SelectionItemPatternId, &IID_ISelectionItemProvider);
	if (s) {
		HRESULT hr = ISelectionItemProvider_Select(s);
		ISelectionItemProvider_Release(s);
		return SUCCEEDED(hr);
	}
	return 0;
}

static int set_value(IRawElementProviderSimple *e, const wchar_t *text) {
	IValueProvider *v = pattern(e, UIA_ValuePatternId, &IID_IValueProvider);
	if (!v) {
		return 0;
	}
	HRESULT hr = IValueProvider_SetValue(v, text);
	IValueProvider_Release(v);
	return SUCCEEDED(hr);
}

UINT hook_uia_message(void) {
	return RegisterWindowMessageW(UIA_ASK_MESSAGE);
}

/* A question being answered: as asked, copied when it came (the host writes the next one into the same memory once
 * it stops waiting), and where its answer goes. */
typedef struct {
	uia_ask *ask, *mine;
	uint32_t request;
} answering;

/* The answer put where the host reads it, only while the host still asks this question, and named by it: one
 * answered late (a program that acts before it answers) is never taken for a later question's. */
static void publish(answering *a) {
	uia_ask *ask = a->ask;
	if (ask->request != a->request || ask->status != UIA_ASKED) {
		return;
	}
	ask->has = a->mine->has, ask->toggle = a->mine->toggle, ask->expand = a->mine->expand, ask->done = a->mine->done;
	ask->range = a->mine->range;
	memcpy(ask->text, a->mine->text, sizeof(ask->text));
	MemoryBarrier();
	ask->answered = a->request;
	MemoryBarrier();
	ask->status = UIA_ANSWERED;
}

/* Answered now, before what was asked is done, and the host let go on. */
static void answer_first(int there, void *context) {
	answering *a = context;
	a->mine->done = there;
	publish(a);
	ReplyMessage(0);
}

void hook_answer_uia(HWND w, WPARAM request, LPARAM host) {
	wchar_t name[64];
	swprintf(name, ARRAYSIZE(name), UIA_ASK_MAPPING, (unsigned long)host);
	HANDLE mapping = OpenFileMappingW(FILE_MAP_ALL_ACCESS, FALSE, name);
	uia_ask *ask = mapping ? MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, 0) : NULL;
	MEMORY_BASIC_INFORMATION view;
	uia_ask *mine = ask && VirtualQuery(ask, &view, sizeof(view)) && view.RegionSize >= sizeof(*ask) ? malloc(sizeof(*mine)) : NULL;
	if (mine && ask->magic == UIA_ASK_MAGIC && ask->request == (uint32_t)request && ask->status == UIA_ASKED && (HWND)(uintptr_t)ask->window == w) {
		memcpy(mine, ask, sizeof(*mine));
		MemoryBarrier();
	}
	answering a = {ask, mine, (uint32_t)request};
	if (mine && mine->magic == UIA_ASK_MAGIC && mine->request == (uint32_t)request && mine->status == UIA_ASKED &&
		(HWND)(uintptr_t)mine->window == w && mine->id_length <= UIA_ASK_MOST_ID) {
		mine->text[UIA_ASK_MOST_TEXT - 1] = 0;
		int of_element = mine->what < UIA_ASK_PAGE_CLICK || mine->what == UIA_ASK_TEXT || mine->what == UIA_ASK_PUT_CARET;
		IRawElementProviderSimple *e = of_element ? element_asked(w, mine) : NULL;
		int stamped = 0;
		/* Of a page of MSHTML's: its object by its record in the copy, clicked or given the focus once answered. */
		if ((mine->what == UIA_ASK_PAGE_CLICK || mine->what == UIA_ASK_PAGE_FOCUS) && mine->id_length == 1) {
			hook_html_act(w, (uint32_t)mine->id[0], mine->what == UIA_ASK_PAGE_FOCUS, answer_first, &a);
		} else if (mine->what == UIA_ASK_PAGE_CLICK || mine->what == UIA_ASK_PAGE_FOCUS) {
			mine->done = 0;
			publish(&a);
		} else if (mine->what == UIA_ASK_PAGE_ACTIVE) {
			int32_t from;
			mine->done = hook_html_active(w, &mine->expand, &mine->has, &from, &mine->toggle, mine->text, UIA_ASK_MOST_TEXT);
			mine->range = from;
			publish(&a);
		} else if (mine->what == UIA_ASK_PAGE_STAMP) {
			long count = 0;
			mine->has = hook_html_stamp(w, &stamped, &count, mine->text, UIA_ASK_MOST_TEXT);
			mine->done = stamped, mine->toggle = (int32_t)count;
			publish(&a);
		}
		if (e) {
			if (mine->what == UIA_ASK_FACTS) {
				facts(e, mine);
			} else if (mine->what == UIA_ASK_ACT) {
				mine->done = act(e, answer_first, &a);
			} else if (mine->what == UIA_ASK_SET_VALUE) {
				mine->done = set_value(e, mine->text);
			} else if (mine->what == UIA_ASK_TEXT) {
				mine->has = hook_uia_text(e, mine);
			} else if (mine->what == UIA_ASK_PUT_CARET) {
				mine->done = hook_uia_put_caret(e, mine->toggle);
			}
			IRawElementProviderSimple_Release(e);
			publish(&a);
		}
	}
	free(mine);
	if (ask) {
		UnmapViewOfFile(ask);
	}
	if (mapping) {
		CloseHandle(mapping);
	}
}
