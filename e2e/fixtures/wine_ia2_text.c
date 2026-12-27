/* The text of the page's objects (IAccessibleText, IAccessibleHypertext),
 * an object inside a text as the link to it (IAccessibleHyperlink), the
 * cells and the table (IAccessibleTableCell, IAccessibleTable2) and a
 * field's text written (IAccessibleEditableText). */
#include "wine_ia2.h"

#include <stddef.h>
#include <wchar.h>

#define TEXT_LONGEST (TEXT_ROOM * MOST_CHILDREN)

IA2TextSegment g_inserted, g_removed;

int is_text_piece(node *n) {
	return n->role == ROLE_SYSTEM_STATICTEXT;
}

int node_text(node *n, wchar_t *out, int room) {
	int length = 0;
	out[0] = 0;
	if (!n->n) {
		wcsncpy(out, n->text, room - 1);
		out[room - 1] = 0;
		return (int)wcslen(out);
	}
	for (int i = 0; i < n->n && length < room - 1; i++) {
		node *c = n->children[i];
		if (is_text_piece(c)) {
			int add = (int)wcslen(c->text);
			add = add < room - 1 - length ? add : room - 1 - length;
			wmemcpy(out + length, c->text, add);
			length += add;
		} else {
			out[length++] = 0xFFFC;
		}
	}
	out[length] = 0;
	return length;
}

LONG node_offset_in_parent(node *n) {
	node *p = n->parent;
	LONG at = 0;
	if (!p || is_text_piece(n)) {
		return -1;
	}
	for (int i = 0; i < p->n; i++) {
		if (p->children[i] == n) {
			return at;
		}
		at += is_text_piece(p->children[i]) ? (LONG)wcslen(p->children[i]->text) : 1;
	}
	return -1;
}

static node *link_at(node *n, LONG index) {
	for (int i = 0, k = 0; i < n->n; i++) {
		if (!is_text_piece(n->children[i]) && k++ == index) {
			return n->children[i];
		}
	}
	return NULL;
}

#define HT(self) NODE_OF(self, ht)

static HRESULT STDMETHODCALLTYPE t_query(IAccessibleHypertext *self, REFIID iid, void **out) {
	return IAccessible2_QueryInterface(&HT(self)->a2, iid, out);
}
static ULONG STDMETHODCALLTYPE t_add_ref(IAccessibleHypertext *self) {
	(void)self;
	return 2;
}
static ULONG STDMETHODCALLTYPE t_release(IAccessibleHypertext *self) {
	(void)self;
	return 1;
}
static HRESULT STDMETHODCALLTYPE t_add_selection(IAccessibleHypertext *self, LONG start, LONG end) {
	(void)self, (void)start, (void)end;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE t_attributes(IAccessibleHypertext *self, LONG offset, LONG *start, LONG *end, BSTR *out) {
	wchar_t text[TEXT_LONGEST];
	*start = 0, *end = node_text(HT(self), text, TEXT_LONGEST);
	(void)offset;
	return bstr(L"font-family:Tahoma;font-size:10pt;", out);
}
static HRESULT STDMETHODCALLTYPE t_caret(IAccessibleHypertext *self, LONG *offset) {
	node *n = HT(self);
	*offset = (n->ia2_states & IA2_STATE_EDITABLE) && n == g_focus ? n->caret : -1;
	return *offset < 0 ? S_FALSE : S_OK;
}
static HRESULT STDMETHODCALLTYPE t_extents(IAccessibleHypertext *self, LONG offset, enum IA2CoordinateType kind, LONG *x, LONG *y, LONG *width, LONG *height) {
	RECT r = node_area(HT(self));
	(void)kind;
	*x = r.left + 8 * offset, *y = r.top, *width = 8, *height = r.bottom - r.top;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE t_n_selections(IAccessibleHypertext *self, LONG *count) {
	(void)self;
	*count = 0;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE t_offset_at(IAccessibleHypertext *self, LONG x, LONG y, enum IA2CoordinateType kind, LONG *offset) {
	node *n = HT(self);
	wchar_t text[TEXT_LONGEST];
	LONG length = node_text(n, text, TEXT_LONGEST);
	RECT r = node_area(n);
	(void)y, (void)kind;
	*offset = (x - r.left) / 8;
	*offset = *offset < 0 ? 0 : *offset > length ? length : *offset;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE t_selection(IAccessibleHypertext *self, LONG index, LONG *start, LONG *end) {
	(void)self, (void)index;
	*start = *end = 0;
	return E_INVALIDARG;
}
static void bounded(LONG length, LONG *start, LONG *end) {
	*end = *end == IA2_TEXT_OFFSET_LENGTH || *end > length ? length : *end;
	*start = *start < 0 ? 0 : *start > *end ? *end : *start;
}
static HRESULT STDMETHODCALLTYPE t_text(IAccessibleHypertext *self, LONG start, LONG end, BSTR *out) {
	wchar_t text[TEXT_LONGEST];
	LONG length = node_text(HT(self), text, TEXT_LONGEST);
	bounded(length, &start, &end);
	*out = SysAllocStringLen(text + start, (UINT)(end - start));
	return S_OK;
}
/* The stretch of `boundary` at `offset`: a character, a word with the spaces after it, or all of it. */
static void stretch(const wchar_t *text, LONG length, LONG offset, enum IA2TextBoundaryType boundary, LONG *start, LONG *end) {
	if (boundary == IA2_TEXT_BOUNDARY_CHAR) {
		*start = offset, *end = offset < length ? offset + 1 : offset;
	} else if (boundary == IA2_TEXT_BOUNDARY_WORD) {
		*start = offset, *end = offset;
		while (*start > 0 && text[*start - 1] != L' ') {
			(*start)--;
		}
		while (*end < length && text[*end] != L' ') {
			(*end)++;
		}
		while (*end < length && text[*end] == L' ') {
			(*end)++;
		}
	} else {
		*start = 0, *end = length;
	}
}
static HRESULT text_around(node *n, LONG offset, enum IA2TextBoundaryType boundary, int step, LONG *start, LONG *end, BSTR *out) {
	wchar_t text[TEXT_LONGEST];
	LONG length = node_text(n, text, TEXT_LONGEST);
	offset = offset == IA2_TEXT_OFFSET_CARET ? n->caret : offset == IA2_TEXT_OFFSET_LENGTH ? length : offset;
	if (offset < 0 || offset > length) {
		*start = *end = 0, *out = NULL;
		return E_INVALIDARG;
	}
	stretch(text, length, offset, boundary, start, end);
	if (step > 0 && *end < length) {
		stretch(text, length, *end, boundary, start, end);
	} else if (step > 0 || (step < 0 && *start == 0)) {
		*start = *end = step > 0 ? length : 0, *out = NULL;
		return S_FALSE;
	} else if (step < 0) {
		stretch(text, length, *start - 1, boundary, start, end);
	}
	*out = SysAllocStringLen(text + *start, (UINT)(*end - *start));
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE t_before(IAccessibleHypertext *self, LONG offset, enum IA2TextBoundaryType b, LONG *start, LONG *end, BSTR *out) {
	return text_around(HT(self), offset, b, -1, start, end, out);
}
static HRESULT STDMETHODCALLTYPE t_after(IAccessibleHypertext *self, LONG offset, enum IA2TextBoundaryType b, LONG *start, LONG *end, BSTR *out) {
	return text_around(HT(self), offset, b, 1, start, end, out);
}
static HRESULT STDMETHODCALLTYPE t_at(IAccessibleHypertext *self, LONG offset, enum IA2TextBoundaryType b, LONG *start, LONG *end, BSTR *out) {
	return text_around(HT(self), offset, b, 0, start, end, out);
}
static HRESULT STDMETHODCALLTYPE t_remove_selection(IAccessibleHypertext *self, LONG index) {
	(void)self, (void)index;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE t_set_caret(IAccessibleHypertext *self, LONG offset) {
	node *n = HT(self);
	wchar_t text[TEXT_LONGEST];
	if (!(n->ia2_states & IA2_STATE_EDITABLE) || offset < 0 || offset > node_text(n, text, TEXT_LONGEST)) {
		return E_INVALIDARG;
	}
	n->caret = offset;
	NotifyWinEvent(IA2_EVENT_TEXT_CARET_MOVED, g_window, OBJID_CLIENT, -n->uid);
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE t_set_selection(IAccessibleHypertext *self, LONG index, LONG start, LONG end) {
	(void)index, (void)end;
	return t_set_caret(self, start);
}
static HRESULT STDMETHODCALLTYPE t_n_characters(IAccessibleHypertext *self, LONG *count) {
	wchar_t text[TEXT_LONGEST];
	*count = node_text(HT(self), text, TEXT_LONGEST);
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE t_scroll_to(IAccessibleHypertext *self, LONG start, LONG end, enum IA2ScrollType how) {
	(void)self, (void)start, (void)end, (void)how;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE t_scroll_to_point(IAccessibleHypertext *self, LONG start, LONG end, enum IA2CoordinateType kind, LONG x, LONG y) {
	(void)self, (void)start, (void)end, (void)kind, (void)x, (void)y;
	return S_OK;
}
static HRESULT segment(const IA2TextSegment *from, IA2TextSegment *out) {
	*out = *from;
	out->text = from->text ? SysAllocString(from->text) : NULL;
	return from->text ? S_OK : S_FALSE;
}
static HRESULT STDMETHODCALLTYPE t_new_text(IAccessibleHypertext *self, IA2TextSegment *out) {
	(void)self;
	return segment(&g_inserted, out);
}
static HRESULT STDMETHODCALLTYPE t_old_text(IAccessibleHypertext *self, IA2TextSegment *out) {
	(void)self;
	return segment(&g_removed, out);
}
static HRESULT STDMETHODCALLTYPE t_n_links(IAccessibleHypertext *self, LONG *count) {
	node *n = HT(self);
	*count = 0;
	for (int i = 0; i < n->n; i++) {
		*count += !is_text_piece(n->children[i]);
	}
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE t_link(IAccessibleHypertext *self, LONG index, IAccessibleHyperlink **out) {
	node *c = link_at(HT(self), index);
	*out = c ? &c->hl : NULL;
	return c ? S_OK : E_INVALIDARG;
}
static HRESULT STDMETHODCALLTYPE t_link_index(IAccessibleHypertext *self, LONG at, LONG *index) {
	node *n = HT(self);
	*index = -1;
	for (LONG i = 0; link_at(n, i); i++) {
		if (node_offset_in_parent(link_at(n, i)) == at) {
			*index = i;
		}
	}
	return S_OK;
}

static IAccessibleHypertextVtbl ht_vtbl = {
	t_query, t_add_ref, t_release, t_add_selection, t_attributes, t_caret, t_extents, t_n_selections, t_offset_at,
	t_selection, t_text, t_before, t_after, t_at, t_remove_selection, t_set_caret, t_set_selection, t_n_characters,
	t_scroll_to, t_scroll_to_point, t_new_text, t_old_text, t_n_links, t_link, t_link_index,
};

#define HL(self) NODE_OF(self, hl)

static HRESULT STDMETHODCALLTYPE l_query(IAccessibleHyperlink *self, REFIID iid, void **out) {
	return IAccessible2_QueryInterface(&HL(self)->a2, iid, out);
}
static ULONG STDMETHODCALLTYPE l_add_ref(IAccessibleHyperlink *self) {
	(void)self;
	return 2;
}
static ULONG STDMETHODCALLTYPE l_release(IAccessibleHyperlink *self) {
	(void)self;
	return 1;
}
static int acts(node *n) {
	return n->role == ROLE_SYSTEM_LINK || n->role == ROLE_SYSTEM_PUSHBUTTON || n->role == ROLE_SYSTEM_CHECKBUTTON;
}
static HRESULT STDMETHODCALLTYPE l_n_actions(IAccessibleHyperlink *self, LONG *count) {
	*count = acts(HL(self));
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE l_do_action(IAccessibleHyperlink *self, LONG index) {
	return index == 0 && node_activate(HL(self)) ? S_OK : E_INVALIDARG;
}
static HRESULT STDMETHODCALLTYPE l_name(IAccessibleHyperlink *self, LONG index, BSTR *out) {
	node *n = HL(self);
	(void)index;
	return bstr(n->role == ROLE_SYSTEM_LINK ? L"jump" : acts(n) ? L"press" : NULL, out);
}
static HRESULT STDMETHODCALLTYPE l_key_binding(IAccessibleHyperlink *self, LONG index, LONG most, BSTR **out, LONG *count) {
	(void)self, (void)index, (void)most;
	*out = NULL, *count = 0;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE l_anchor(IAccessibleHyperlink *self, LONG index, VARIANT *out) {
	(void)index;
	V_VT(out) = VT_DISPATCH, V_DISPATCH(out) = (IDispatch *)&HL(self)->a2;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE l_anchor_target(IAccessibleHyperlink *self, LONG index, VARIANT *out) {
	node *n = HL(self);
	(void)index;
	VariantInit(out);
	if (!n->target) {
		return S_FALSE;
	}
	V_VT(out) = VT_BSTR, V_BSTR(out) = SysAllocString(n->target);
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE l_start(IAccessibleHyperlink *self, LONG *index) {
	*index = node_offset_in_parent(HL(self));
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE l_end(IAccessibleHyperlink *self, LONG *index) {
	*index = node_offset_in_parent(HL(self)) + 1;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE l_valid(IAccessibleHyperlink *self, boolean *valid) {
	(void)self;
	*valid = TRUE;
	return S_OK;
}

static IAccessibleHyperlinkVtbl hl_vtbl = {
	l_query, l_add_ref, l_release, l_n_actions, l_do_action, l_name, l_key_binding, l_name, l_name,
	l_anchor, l_anchor_target, l_start, l_end, l_valid,
};

#define CELL(self) NODE_OF(self, cell)

static HRESULT STDMETHODCALLTYPE c_query(IAccessibleTableCell *self, REFIID iid, void **out) {
	return IAccessible2_QueryInterface(&CELL(self)->a2, iid, out);
}
static ULONG STDMETHODCALLTYPE c_add_ref(IAccessibleTableCell *self) {
	(void)self;
	return 2;
}
static ULONG STDMETHODCALLTYPE c_release(IAccessibleTableCell *self) {
	(void)self;
	return 1;
}
static HRESULT STDMETHODCALLTYPE c_one(IAccessibleTableCell *self, LONG *count) {
	(void)self;
	*count = 1;
	return S_OK;
}
static node *table_of(node *cell) {
	return cell->parent ? cell->parent->parent : NULL;
}
/* A data cell's header is the cell above it in the first row. */
static HRESULT STDMETHODCALLTYPE c_column_headers(IAccessibleTableCell *self, IUnknown ***out, LONG *count) {
	node *n = CELL(self), *header = n->row > 0 ? table_cell(table_of(n), 0, n->column) : NULL;
	*out = NULL, *count = 0;
	if (!header) {
		return S_FALSE;
	}
	*out = CoTaskMemAlloc(sizeof(IUnknown *));
	(*out)[0] = (IUnknown *)&header->a2, *count = 1;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE c_column(IAccessibleTableCell *self, LONG *index) {
	*index = CELL(self)->column;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE c_row_headers(IAccessibleTableCell *self, IUnknown ***out, LONG *count) {
	(void)self;
	*out = NULL, *count = 0;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE c_row(IAccessibleTableCell *self, LONG *index) {
	*index = CELL(self)->row;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE c_selected(IAccessibleTableCell *self, boolean *selected) {
	(void)self;
	*selected = FALSE;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE c_extents(IAccessibleTableCell *self, LONG *row, LONG *column, LONG *rows, LONG *columns, boolean *selected) {
	node *n = CELL(self);
	*row = n->row, *column = n->column, *rows = *columns = 1, *selected = FALSE;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE c_table(IAccessibleTableCell *self, IUnknown **out) {
	node *table = table_of(CELL(self));
	*out = table ? (IUnknown *)&table->a2 : NULL;
	return table ? S_OK : S_FALSE;
}

static IAccessibleTableCellVtbl cell_vtbl = {
	c_query, c_add_ref, c_release, c_one, c_column_headers, c_column, c_one, c_row_headers, c_row, c_selected, c_extents, c_table,
};

void node_init_text(node *n) {
	n->ht.lpVtbl = &ht_vtbl;
	n->hl.lpVtbl = &hl_vtbl;
	n->cell.lpVtbl = &cell_vtbl;
}
