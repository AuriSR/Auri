/* The objects a program gives through UI Automation alone (as Qt's and
 * WPF's do, answering WM_GETOBJECT for UiaRootObjectId only), read as the
 * program's own objects are (access_msaa.c): each element is given to it
 * as an IAccessible of the host's own, the way Windows' UI Automation
 * gives such a program's elements to MSAA's clients (Wine's gives none).
 * One stands for each element while it is held (found again by the
 * element's runtime id), so that the table of objects knows an element
 * however it was come to. What it says it is comes of access_uia_read.c;
 * what UI Automation says happens is heard by access_uia_events.c. UI
 * Automation is started when a window first gives its elements; everything
 * here runs on the access thread. */
#define COBJMACROS
#include "access.h"
#include "access_uia.h"

#include <stdlib.h>
#include <string.h>

/* How long an element's children are taken to be the same. */
#define CHILDREN_KEPT_MS 300
#define MOST_CHILDREN 2048

typedef struct uia_object {
	IAccessible acc;
	LONG refs;
	IUIAutomationElement *element;
	SAFEARRAY *id;
	HWND window;
	IUIAutomationElement **children;
	int child_count;
	DWORD children_read;
	uia_facts facts;
	struct uia_object *next;
} uia_object;

static IUIAutomation *g_uia;
static IUIAutomationTreeWalker *g_walker;
static IUIAutomationCondition *g_has_focus;
static uia_object *g_held;

#define OF(p) ((uia_object *)(p))

static IAccessibleVtbl g_vtbl;

static void forget_children(uia_object *o) {
	for (int i = 0; i < o->child_count; i++) {
		IUIAutomationElement_Release(o->children[i]);
	}
	free(o->children);
	o->children = NULL, o->child_count = 0;
}

static int same_id(SAFEARRAY *a, SAFEARRAY *b) {
	int *x, *y;
	LONG n = access_uia_id_numbers(a, &x), m = access_uia_id_numbers(b, &y);
	int same = n > 0 && n == m && memcmp(x, y, (size_t)n * sizeof(int)) == 0;
	if (x) {
		SafeArrayUnaccessData(a);
	}
	if (y) {
		SafeArrayUnaccessData(b);
	}
	return same;
}

IAccessible *access_uia_object(IUIAutomationElement *element, HWND w) {
	SAFEARRAY *id = element ? access_uia_runtime_id(element) : NULL;
	if (!id) {
		return NULL;
	}
	for (uia_object *o = g_held; o; o = o->next) {
		if (o->window == w && same_id(o->id, id)) {
			SafeArrayDestroy(id);
			IAccessible_AddRef(&o->acc);
			return &o->acc;
		}
	}
	uia_object *o = calloc(1, sizeof(*o));
	if (!o) {
		SafeArrayDestroy(id);
		return NULL;
	}
	o->acc.lpVtbl = &g_vtbl, o->refs = 1, o->element = element, o->id = id, o->window = w, o->next = g_held;
	IUIAutomationElement_AddRef(element);
	g_held = o;
	return &o->acc;
}

IUIAutomationElement *access_uia_element(IAccessible *acc) {
	return acc && acc->lpVtbl == &g_vtbl ? OF(acc)->element : NULL;
}

static HRESULT STDMETHODCALLTYPE query(IAccessible *self, REFIID iid, void **out) {
	if (IsEqualIID(iid, &IID_IUnknown) || IsEqualIID(iid, &IID_IDispatch) || IsEqualIID(iid, &IID_IAccessible)) {
		*out = self;
		IAccessible_AddRef(self);
		return S_OK;
	}
	*out = NULL;
	return E_NOINTERFACE;
}

static ULONG STDMETHODCALLTYPE add_ref(IAccessible *self) {
	return (ULONG)++OF(self)->refs;
}

static ULONG STDMETHODCALLTYPE release(IAccessible *self) {
	uia_object *o = OF(self);
	if (--o->refs > 0) {
		return (ULONG)o->refs;
	}
	for (uia_object **at = &g_held; *at; at = &(*at)->next) {
		if (*at == o) {
			*at = o->next;
			break;
		}
	}
	forget_children(o);
	access_uia_forget_facts(&o->facts);
	IUIAutomationElement_Release(o->element);
	if (o->id) {
		SafeArrayDestroy(o->id);
	}
	free(o);
	return 0;
}

static HRESULT STDMETHODCALLTYPE type_info_count(IAccessible *self, UINT *count) {
	(void)self;
	*count = 0;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE type_info(IAccessible *self, UINT n, LCID l, ITypeInfo **out) {
	(void)self, (void)n, (void)l;
	*out = NULL;
	return E_NOTIMPL;
}

static HRESULT STDMETHODCALLTYPE ids_of_names(IAccessible *self, REFIID iid, LPOLESTR *names, UINT n, LCID l, DISPID *ids) {
	(void)self, (void)iid, (void)names, (void)n, (void)l, (void)ids;
	return E_NOTIMPL;
}

static HRESULT STDMETHODCALLTYPE invoke(IAccessible *self, DISPID id, REFIID iid, LCID l, WORD flags, DISPPARAMS *p, VARIANT *r, EXCEPINFO *e, UINT *a) {
	(void)self, (void)id, (void)iid, (void)l, (void)flags, (void)p, (void)r, (void)e, (void)a;
	return E_NOTIMPL;
}

/* Only the element itself is asked about: its children are objects of their own. */
static int is_self(VARIANT child) {
	return V_VT(&child) == VT_I4 && V_I4(&child) == CHILDID_SELF;
}

static HRESULT dispatch_of(IUIAutomationElement *element, HWND w, IDispatch **out) {
	*out = (IDispatch *)access_uia_object(element, w);
	return *out ? S_OK : S_FALSE;
}

static HRESULT object_answer(IUIAutomationElement *found, HWND w, VARIANT *out) {
	IDispatch *d = NULL;
	if (found && dispatch_of(found, w, &d) == S_OK) {
		V_VT(out) = VT_DISPATCH, V_DISPATCH(out) = d;
	}
	if (found) {
		IUIAutomationElement_Release(found);
	}
	return V_VT(out) == VT_DISPATCH ? S_OK : S_FALSE;
}

static HRESULT STDMETHODCALLTYPE parent(IAccessible *self, IDispatch **out) {
	uia_object *o = OF(self);
	IUIAutomationElement *up = NULL;
	*out = NULL;
	if (FAILED(IUIAutomationTreeWalker_GetParentElement(g_walker, o->element, &up)) || !up) {
		return S_FALSE;
	}
	/* Above the window's root is no object of the program's: a parent of another window's. One of no window of its
	 * own (0) is a container in this one. */
	VARIANT native;
	int of_window = access_uia_property(up, UIA_NativeWindowHandlePropertyId, &native) && V_VT(&native) == VT_I4 && V_I4(&native);
	HRESULT hr = of_window && (HWND)(LONG_PTR)V_I4(&native) != o->window ? S_FALSE : dispatch_of(up, o->window, out);
	VariantClear(&native);
	IUIAutomationElement_Release(up);
	return hr;
}

static void read_children(uia_object *o) {
	if (o->children && GetTickCount() - o->children_read < CHILDREN_KEPT_MS) {
		return;
	}
	forget_children(o);
	/* Room as they come, not for the most an object may have: every object read keeps its children. */
	int room = 8;
	o->children = calloc((size_t)room, sizeof(*o->children));
	o->children_read = GetTickCount();
	IUIAutomationElement *c = NULL;
	if (!o->children || FAILED(IUIAutomationTreeWalker_GetFirstChildElement(g_walker, o->element, &c))) {
		return;
	}
	while (c && o->child_count < MOST_CHILDREN) {
		if (o->child_count == room) {
			IUIAutomationElement **more = realloc(o->children, sizeof(*o->children) * (size_t)room * 2);
			if (!more) {
				break;
			}
			o->children = more, room *= 2;
		}
		o->children[o->child_count++] = c;
		IUIAutomationElement *next = NULL;
		if (FAILED(IUIAutomationTreeWalker_GetNextSiblingElement(g_walker, c, &next))) {
			next = NULL;
		}
		c = next;
	}
	if (c) {
		IUIAutomationElement_Release(c);
	}
}

static HRESULT STDMETHODCALLTYPE child_count(IAccessible *self, LONG *count) {
	uia_object *o = OF(self);
	o->children_read = GetTickCount() - CHILDREN_KEPT_MS;
	read_children(o);
	*count = o->child_count;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE child(IAccessible *self, VARIANT which, IDispatch **out) {
	uia_object *o = OF(self);
	*out = NULL;
	if (V_VT(&which) != VT_I4 || V_I4(&which) <= 0) {
		return E_INVALIDARG;
	}
	read_children(o);
	return V_I4(&which) <= o->child_count ? dispatch_of(o->children[V_I4(&which) - 1], o->window, out) : E_INVALIDARG;
}

static HRESULT text_answer(HRESULT got, BSTR text, BSTR *out) {
	*out = NULL;
	if (FAILED(got) || !text || !text[0]) {
		SysFreeString(text);
		return S_FALSE;
	}
	*out = text;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE name(IAccessible *self, VARIANT c, BSTR *out) {
	BSTR text = NULL;
	if (!is_self(c)) {
		return E_INVALIDARG;
	}
	HRESULT got = IUIAutomationElement_get_CurrentName(OF(self)->element, &text);
	return text_answer(got, text, out);
}

static HRESULT STDMETHODCALLTYPE value(IAccessible *self, VARIANT c, BSTR *out) {
	BSTR text = NULL;
	if (!is_self(c)) {
		return E_INVALIDARG;
	}
	HRESULT got = access_uia_value_of(OF(self)->window, OF(self)->element, &OF(self)->facts, &text);
	return text_answer(got, text, out);
}

static HRESULT STDMETHODCALLTYPE description(IAccessible *self, VARIANT c, BSTR *out) {
	*out = is_self(c) ? access_uia_text(OF(self)->element, UIA_HelpTextPropertyId) : NULL;
	return !is_self(c) ? E_INVALIDARG : *out ? S_OK : S_FALSE;
}

static HRESULT STDMETHODCALLTYPE role(IAccessible *self, VARIANT c, VARIANT *out) {
	VariantInit(out);
	if (!is_self(c)) {
		return E_INVALIDARG;
	}
	V_VT(out) = VT_I4, V_I4(out) = access_uia_role(OF(self)->element);
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE state(IAccessible *self, VARIANT c, VARIANT *out) {
	VariantInit(out);
	if (!is_self(c)) {
		return E_INVALIDARG;
	}
	V_VT(out) = VT_I4, V_I4(out) = access_uia_state_of(OF(self)->window, OF(self)->element, &OF(self)->facts);
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE help(IAccessible *self, VARIANT c, BSTR *out) {
	(void)self, (void)c;
	*out = NULL;
	return S_FALSE;
}

static HRESULT STDMETHODCALLTYPE help_topic(IAccessible *self, BSTR *file, VARIANT c, LONG *topic) {
	(void)self, (void)c;
	*file = NULL, *topic = 0;
	return S_FALSE;
}

static HRESULT STDMETHODCALLTYPE shortcut(IAccessible *self, VARIANT c, BSTR *out) {
	*out = is_self(c) ? access_uia_text(OF(self)->element, UIA_AccessKeyPropertyId) : NULL;
	return !is_self(c) ? E_INVALIDARG : *out ? S_OK : S_FALSE;
}

/* The element below it that has the focus (Wine's UI Automation finds none of a program's own: it is looked for). */
static HRESULT STDMETHODCALLTYPE focus(IAccessible *self, VARIANT *out) {
	uia_object *o = OF(self);
	VariantInit(out);
	if (access_uia_bool(o->element, UIA_HasKeyboardFocusPropertyId, 0)) {
		V_VT(out) = VT_I4, V_I4(out) = CHILDID_SELF;
		return S_OK;
	}
	IUIAutomationElement *found = NULL;
	if (!g_has_focus || FAILED(IUIAutomationElement_FindFirst(o->element, TreeScope_Descendants, g_has_focus, &found))) {
		return S_FALSE;
	}
	return object_answer(found, o->window, out);
}

static HRESULT STDMETHODCALLTYPE selection(IAccessible *self, VARIANT *out) {
	(void)self;
	VariantInit(out);
	return S_FALSE;
}

static HRESULT STDMETHODCALLTYPE default_action(IAccessible *self, VARIANT c, BSTR *out) {
	(void)self, (void)c;
	*out = NULL;
	return S_FALSE;
}

static HRESULT STDMETHODCALLTYPE take(IAccessible *self, LONG flags, VARIANT c) {
	IUIAutomationElement *e = OF(self)->element;
	if (!is_self(c)) {
		return E_INVALIDARG;
	}
	HRESULT hr = S_OK;
	if (flags & SELFLAG_TAKEFOCUS) {
		hr = IUIAutomationElement_SetFocus(e);
	}
	IUIAutomationSelectionItemPattern *p = NULL;
	if (flags & SELFLAG_TAKESELECTION) {
		p = access_uia_pattern(e, UIA_SelectionItemPatternId, &IID_IUIAutomationSelectionItemPattern);
	}
	if (p) {
		hr = IUIAutomationSelectionItemPattern_Select(p);
		IUIAutomationSelectionItemPattern_Release(p);
	}
	return hr;
}

static HRESULT STDMETHODCALLTYPE location(IAccessible *self, LONG *x, LONG *y, LONG *width, LONG *height, VARIANT c) {
	RECT r = {0};
	*x = *y = *width = *height = 0;
	if (!is_self(c) || FAILED(IUIAutomationElement_get_CurrentBoundingRectangle(OF(self)->element, &r))) {
		return S_FALSE;
	}
	*x = r.left, *y = r.top, *width = r.right - r.left, *height = r.bottom - r.top;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE navigate(IAccessible *self, LONG direction, VARIANT start, VARIANT *out) {
	(void)self, (void)direction, (void)start;
	VariantInit(out);
	return E_NOTIMPL;
}

static HRESULT STDMETHODCALLTYPE hit_test(IAccessible *self, LONG x, LONG y, VARIANT *out) {
	uia_object *o = OF(self);
	VariantInit(out);
	IUIAutomationElement *at = NULL;
	POINT p = {x, y};
	if (FAILED(IUIAutomation_ElementFromPoint(g_uia, p, &at)) || !at) {
		return S_FALSE;
	}
	/* Itself, said as MSAA says it, so that the walk down ends; nothing of another window's (a pop-up over it). */
	BOOL same = FALSE;
	HWND in = access_uia_window_of(at);
	if ((in && in != o->window) || (SUCCEEDED(IUIAutomation_CompareElements(g_uia, at, o->element, &same)) && same)) {
		IUIAutomationElement_Release(at);
		if (!same) {
			return S_FALSE;
		}
		V_VT(out) = VT_I4, V_I4(out) = CHILDID_SELF;
		return S_OK;
	}
	return object_answer(at, o->window, out);
}

static HRESULT STDMETHODCALLTYPE do_default(IAccessible *self, VARIANT c) {
	return is_self(c) ? access_uia_do(OF(self)->window, OF(self)->element, &OF(self)->facts) : E_INVALIDARG;
}

static HRESULT STDMETHODCALLTYPE put_name(IAccessible *self, VARIANT c, BSTR text) {
	(void)self, (void)c, (void)text;
	return E_NOTIMPL;
}

static HRESULT STDMETHODCALLTYPE put_value(IAccessible *self, VARIANT c, BSTR text) {
	return is_self(c) ? access_uia_set_value(OF(self)->window, OF(self)->element, &OF(self)->facts, text) : E_INVALIDARG;
}

static IAccessibleVtbl g_vtbl = {
	query, add_ref, release, type_info_count, type_info, ids_of_names, invoke, parent, child_count, child, name, value, description, role, state, help,
	help_topic, shortcut, focus, selection, default_action, take, location, navigate, hit_test, do_default, put_name, put_value,
};

/* UI Automation, and what it is asked with, made. */
static int start(void) {
	if (g_walker) {
		return 1;
	}
	if (!g_uia && FAILED(CoCreateInstance(&CLSID_CUIAutomation, NULL, CLSCTX_INPROC_SERVER, &IID_IUIAutomation, (void **)&g_uia))) {
		g_uia = NULL;
		return 0;
	}
	/* Every element: Wine has no views of its own (no ControlViewWalker). */
	IUIAutomationCondition *all = NULL;
	if (SUCCEEDED(IUIAutomation_CreateTrueCondition(g_uia, &all)) && all) {
		if (FAILED(IUIAutomation_CreateTreeWalker(g_uia, all, &g_walker))) {
			g_walker = NULL;
		}
		IUIAutomationCondition_Release(all);
	}
	VARIANT yes;
	V_VT(&yes) = VT_BOOL, V_BOOL(&yes) = VARIANT_TRUE;
	if (g_walker && FAILED(IUIAutomation_CreatePropertyCondition(g_uia, UIA_HasKeyboardFocusPropertyId, yes, &g_has_focus))) {
		g_has_focus = NULL;
	}
	return g_walker != NULL;
}

IAccessible *access_uia_root(HWND w) {
	DWORD_PTR answer = 0;
	if (!SendMessageTimeoutW(w, WM_GETOBJECT, 0, (LPARAM)UiaRootObjectId, SMTO_ABORTIFHUNG | SMTO_BLOCK, ACCESS_ANSWER_MS, &answer) || (LRESULT)answer <= 0) {
		return NULL;
	}
	/* What it answered taken, so that it is not kept in the program for nothing. */
	IUnknown *given = NULL;
	if (SUCCEEDED(ObjectFromLresult((LRESULT)answer, &IID_IUnknown, 0, (void **)&given)) && given) {
		IUnknown_Release(given);
	}
	IUIAutomationElement *root = NULL;
	if (!start() || FAILED(IUIAutomation_ElementFromHandle(g_uia, (UIA_HWND)w, &root)) || !root) {
		return NULL;
	}
	IAccessible *acc = access_uia_object(root, w);
	if (acc) {
		access_uia_listen(g_uia, w, root);
	}
	IUIAutomationElement_Release(root);
	return acc;
}

void access_uia_stop(void) {
	access_uia_deaf(g_uia);
	access_uia_ask_stop();
	if (g_has_focus) {
		IUIAutomationCondition_Release(g_has_focus);
		g_has_focus = NULL;
	}
	if (g_walker) {
		IUIAutomationTreeWalker_Release(g_walker);
		g_walker = NULL;
	}
	if (g_uia) {
		IUIAutomation_Release(g_uia);
		g_uia = NULL;
	}
}
