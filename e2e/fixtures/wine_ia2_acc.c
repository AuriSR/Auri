/* The page's objects as MSAA and IAccessible2 have them, and how one is
 * asked for another interface of it: directly, or through its service
 * provider as IAccessible2 asks (QueryService of IID_IAccessible). */
#include "wine_ia2.h"

#include <stddef.h>
#include <wchar.h>

#define A2(self) NODE_OF(self, a2)

HRESULT bstr(const wchar_t *t, BSTR *out) {
	*out = t ? SysAllocString(t) : NULL;
	return t ? S_OK : S_FALSE;
}

static int is_self(VARIANT v) {
	return V_VT(&v) == VT_I4 && V_I4(&v) == CHILDID_SELF;
}

static HRESULT query_node(node *n, REFIID iid, void **out) {
	if (IsEqualIID(iid, &IID_IUnknown) || IsEqualIID(iid, &IID_IDispatch) || IsEqualIID(iid, &IID_IAccessible) || IsEqualIID(iid, &IID_IAccessible2)) {
		*out = &n->a2;
	} else if (IsEqualIID(iid, &IID_IServiceProvider)) {
		*out = &n->sp;
	} else if (n->has_text && (IsEqualIID(iid, &IID_IAccessibleText) || IsEqualIID(iid, &IID_IAccessibleHypertext))) {
		*out = &n->ht;
	} else if (n->parent && n->parent->has_text && !is_text_piece(n) && (IsEqualIID(iid, &IID_IAccessibleHyperlink) || IsEqualIID(iid, &IID_IAccessibleAction))) {
		*out = &n->hl;
	} else if (n->row >= 0 && IsEqualIID(iid, &IID_IAccessibleTableCell)) {
		*out = &n->cell;
	} else if (n->role == ROLE_SYSTEM_TABLE && IsEqualIID(iid, &IID_IAccessibleTable2)) {
		*out = &n->table;
	} else if ((n->ia2_states & IA2_STATE_EDITABLE) && IsEqualIID(iid, &IID_IAccessibleEditableText)) {
		*out = &n->et;
	} else {
		*out = NULL;
		return E_NOINTERFACE;
	}
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE a_query(IAccessible2 *self, REFIID iid, void **out) {
	return query_node(A2(self), iid, out);
}
static ULONG STDMETHODCALLTYPE a_add_ref(IAccessible2 *self) {
	(void)self;
	return 2;
}
static ULONG STDMETHODCALLTYPE a_release(IAccessible2 *self) {
	(void)self;
	return 1;
}
static HRESULT STDMETHODCALLTYPE a_type_info_count(IAccessible2 *self, UINT *n) {
	(void)self;
	*n = 0;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_type_info(IAccessible2 *self, UINT i, LCID l, ITypeInfo **t) {
	(void)self, (void)i, (void)l, (void)t;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE a_ids(IAccessible2 *self, REFIID iid, LPOLESTR *names, UINT count, LCID l, DISPID *ids) {
	(void)self, (void)iid, (void)names, (void)count, (void)l, (void)ids;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE a_invoke(IAccessible2 *self, DISPID id, REFIID iid, LCID l, WORD flags, DISPPARAMS *p, VARIANT *r, EXCEPINFO *e, UINT *a) {
	(void)self, (void)id, (void)iid, (void)l, (void)flags, (void)p, (void)r, (void)e, (void)a;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE a_parent(IAccessible2 *self, IDispatch **out) {
	node *n = A2(self);
	*out = n->parent ? (IDispatch *)&n->parent->a2 : NULL;
	return n->parent ? S_OK : S_FALSE;
}
static HRESULT STDMETHODCALLTYPE a_child_count(IAccessible2 *self, LONG *count) {
	*count = A2(self)->n;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_child(IAccessible2 *self, VARIANT id, IDispatch **out) {
	node *n = A2(self), *found = NULL;
	*out = NULL;
	if (V_VT(&id) != VT_I4) {
		return E_INVALIDARG;
	}
	/* A positive id is a child's place from 1; a negative one any object's unique id, as browsers have it. */
	if (V_I4(&id) > 0 && V_I4(&id) <= n->n) {
		found = n->children[V_I4(&id) - 1];
	} else if (V_I4(&id) < 0) {
		found = node_by_uid(-V_I4(&id));
	}
	if (!found) {
		return E_INVALIDARG;
	}
	*out = (IDispatch *)&found->a2;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_name(IAccessible2 *self, VARIANT id, BSTR *out) {
	node *n = A2(self);
	if (!is_self(id)) {
		return E_INVALIDARG;
	}
	return bstr(n->name ? n->name : (is_text_piece(n) ? n->text : NULL), out);
}
static HRESULT STDMETHODCALLTYPE a_value(IAccessible2 *self, VARIANT id, BSTR *out) {
	node *n = A2(self);
	if (!is_self(id)) {
		return E_INVALIDARG;
	}
	/* A link's value is where it leads; a field's, its text. */
	return bstr(n->target ? n->target : ((n->ia2_states & IA2_STATE_EDITABLE) ? n->text : NULL), out);
}
static HRESULT STDMETHODCALLTYPE a_description(IAccessible2 *self, VARIANT id, BSTR *out) {
	(void)self, (void)id;
	*out = NULL;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE a_role(IAccessible2 *self, VARIANT id, VARIANT *out) {
	if (!is_self(id)) {
		return E_INVALIDARG;
	}
	V_VT(out) = VT_I4, V_I4(out) = A2(self)->role;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_state(IAccessible2 *self, VARIANT id, VARIANT *out) {
	node *n = A2(self);
	if (!is_self(id)) {
		return E_INVALIDARG;
	}
	V_VT(out) = VT_I4, V_I4(out) = n->states | (n == g_focus ? STATE_SYSTEM_FOCUSED : 0);
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_help(IAccessible2 *self, VARIANT id, BSTR *out) {
	(void)self, (void)id;
	*out = NULL;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE a_help_topic(IAccessible2 *self, BSTR *file, VARIANT id, LONG *topic) {
	(void)self, (void)file, (void)id, (void)topic;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE a_shortcut(IAccessible2 *self, VARIANT id, BSTR *out) {
	(void)self, (void)id;
	*out = NULL;
	return S_FALSE;
}
static int holds(node *outer, node *inner) {
	for (; inner; inner = inner->parent) {
		if (inner == outer) {
			return 1;
		}
	}
	return 0;
}
static HRESULT STDMETHODCALLTYPE a_focus(IAccessible2 *self, VARIANT *out) {
	node *n = A2(self);
	VariantInit(out);
	if (g_focus == n) {
		V_VT(out) = VT_I4, V_I4(out) = CHILDID_SELF;
	} else if (g_focus && holds(n, g_focus)) {
		V_VT(out) = VT_DISPATCH, V_DISPATCH(out) = (IDispatch *)&g_focus->a2;
	}
	return V_VT(out) == VT_EMPTY ? S_FALSE : S_OK;
}
static HRESULT STDMETHODCALLTYPE a_selection(IAccessible2 *self, VARIANT *out) {
	(void)self;
	VariantInit(out);
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE a_default_action(IAccessible2 *self, VARIANT id, BSTR *out) {
	node *n = A2(self);
	(void)id;
	return bstr(n->role == ROLE_SYSTEM_LINK ? L"jump" : n->role == ROLE_SYSTEM_PUSHBUTTON ? L"press" : n->role == ROLE_SYSTEM_CHECKBUTTON ? L"check" : NULL, out);
}
static HRESULT STDMETHODCALLTYPE a_select(IAccessible2 *self, LONG flags, VARIANT id) {
	node *n = A2(self);
	if (!is_self(id) || !(flags & SELFLAG_TAKEFOCUS) || !(n->states & STATE_SYSTEM_FOCUSABLE)) {
		return S_FALSE;
	}
	node_focus(n);
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_location(IAccessible2 *self, LONG *left, LONG *top, LONG *width, LONG *height, VARIANT id) {
	RECT r = node_area(A2(self));
	(void)id;
	*left = r.left, *top = r.top, *width = r.right - r.left, *height = r.bottom - r.top;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_navigate(IAccessible2 *self, LONG dir, VARIANT start, VARIANT *out) {
	(void)self, (void)dir, (void)start;
	VariantInit(out);
	return E_NOTIMPL;
}
static node *deepest_at(node *n, POINT p) {
	for (int i = 0; i < n->n; i++) {
		RECT r = node_area(n->children[i]);
		if (PtInRect(&r, p)) {
			return deepest_at(n->children[i], p);
		}
	}
	return n;
}
static HRESULT STDMETHODCALLTYPE a_hit_test(IAccessible2 *self, LONG x, LONG y, VARIANT *out) {
	node *n = A2(self);
	POINT p = {x, y};
	RECT r = node_area(n);
	VariantInit(out);
	if (!PtInRect(&r, p)) {
		return S_FALSE;
	}
	node *at = deepest_at(n, p);
	if (at == n) {
		V_VT(out) = VT_I4, V_I4(out) = CHILDID_SELF;
	} else {
		V_VT(out) = VT_DISPATCH, V_DISPATCH(out) = (IDispatch *)&at->a2;
	}
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_do_default(IAccessible2 *self, VARIANT id) {
	(void)id;
	return node_activate(A2(self)) ? S_OK : DISP_E_MEMBERNOTFOUND;
}
static HRESULT STDMETHODCALLTYPE a_put_name(IAccessible2 *self, VARIANT id, BSTR name) {
	(void)self, (void)id, (void)name;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE a_put_value(IAccessible2 *self, VARIANT id, BSTR value) {
	(void)self, (void)id, (void)value;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE a_n_relations(IAccessible2 *self, LONG *count) {
	(void)self;
	*count = 0;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_relation(IAccessible2 *self, LONG index, IAccessibleRelation **out) {
	(void)self, (void)index;
	*out = NULL;
	return E_INVALIDARG;
}
static HRESULT STDMETHODCALLTYPE a_relations(IAccessible2 *self, LONG most, IAccessibleRelation **out, LONG *count) {
	(void)self, (void)most, (void)out;
	*count = 0;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE a_ia2_role(IAccessible2 *self, LONG *role) {
	node *n = A2(self);
	*role = n->ia2_role ? n->ia2_role : n->role;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_scroll_to(IAccessible2 *self, enum IA2ScrollType how) {
	(void)self, (void)how;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_scroll_to_point(IAccessible2 *self, enum IA2CoordinateType kind, LONG x, LONG y) {
	(void)self, (void)kind, (void)x, (void)y;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_group_position(IAccessible2 *self, LONG *level, LONG *similar, LONG *position) {
	node *n = A2(self);
	*level = *similar = *position = 0;
	if (n->role == ROLE_SYSTEM_LISTITEM && n->parent) {
		*level = 1, *similar = n->parent->n;
		for (int i = 0; i < n->parent->n; i++) {
			if (n->parent->children[i] == n) {
				*position = i + 1;
			}
		}
	}
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_states(IAccessible2 *self, AccessibleStates *states) {
	*states = A2(self)->ia2_states;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_extended_role(IAccessible2 *self, BSTR *out) {
	(void)self;
	*out = NULL;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE a_n_extended_states(IAccessible2 *self, LONG *count) {
	(void)self;
	*count = 0;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_extended_states(IAccessible2 *self, LONG most, BSTR **out, LONG *count) {
	(void)self, (void)most;
	*out = NULL, *count = 0;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE a_unique_id(IAccessible2 *self, LONG *id) {
	*id = A2(self)->uid;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_window(IAccessible2 *self, HWND *out) {
	(void)self;
	*out = g_window;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_index(IAccessible2 *self, LONG *index) {
	node *n = A2(self);
	*index = -1;
	for (int i = 0; n->parent && i < n->parent->n; i++) {
		if (n->parent->children[i] == n) {
			*index = i;
		}
	}
	return *index < 0 ? S_FALSE : S_OK;
}
static HRESULT STDMETHODCALLTYPE a_locale(IAccessible2 *self, IA2Locale *locale) {
	(void)self;
	locale->language = SysAllocString(L"en"), locale->country = NULL, locale->variant = NULL;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE a_attributes(IAccessible2 *self, BSTR *out) {
	return bstr(A2(self)->attributes, out);
}

static IAccessible2Vtbl a2_vtbl = {
	a_query, a_add_ref, a_release, a_type_info_count, a_type_info, a_ids, a_invoke,
	a_parent, a_child_count, a_child, a_name, a_value, a_description, a_role, a_state, a_help, a_help_topic,
	a_shortcut, a_focus, a_selection, a_default_action, a_select, a_location, a_navigate, a_hit_test,
	a_do_default, a_put_name, a_put_value,
	a_n_relations, a_relation, a_relations, a_ia2_role, a_scroll_to, a_scroll_to_point, a_group_position,
	a_states, a_extended_role, a_extended_role, a_n_extended_states, a_extended_states, a_extended_states,
	a_unique_id, a_window, a_index, a_locale, a_attributes,
};

#define SP(self) NODE_OF(self, sp)

static HRESULT STDMETHODCALLTYPE s_query(IServiceProvider *self, REFIID iid, void **out) {
	return query_node(SP(self), iid, out);
}
static ULONG STDMETHODCALLTYPE s_add_ref(IServiceProvider *self) {
	(void)self;
	return 2;
}
static ULONG STDMETHODCALLTYPE s_release(IServiceProvider *self) {
	(void)self;
	return 1;
}
/* IAccessible2 is a service of IAccessible's. */
static HRESULT STDMETHODCALLTYPE s_service(IServiceProvider *self, REFGUID service, REFIID iid, void **out) {
	if (!IsEqualGUID(service, &IID_IAccessible) && !IsEqualGUID(service, &IID_IAccessible2)) {
		*out = NULL;
		return E_NOINTERFACE;
	}
	return query_node(SP(self), iid, out);
}

static IServiceProviderVtbl sp_vtbl = {s_query, s_add_ref, s_release, s_service};

void node_init_com(node *n) {
	n->a2.lpVtbl = &a2_vtbl;
	n->sp.lpVtbl = &sp_vtbl;
	node_init_text(n);
}
