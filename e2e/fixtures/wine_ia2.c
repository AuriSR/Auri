/* A page a program shows through IAccessible2, as browsers and the
 * programs made with them show theirs, for Auri to read under Wine
 * (e2e/harness/scenario_wine_access.sh): a heading, the site's links in a
 * navigation landmark, a paragraph with a link in its text, a list, an
 * order form (a field, a check box, a button), a status line that is a
 * live region, and a table with a row of headers. The window's object of
 * its client area (WM_GETOBJECT) holds the document; every object gives
 * IAccessible2 as a service of its IAccessible, has a unique id that the
 * window's object finds it by as a negative child id, and is told of by
 * that id in events, as browsers tell. Tab and Shift+Tab move the focus
 * among the links and the form; the field is typed in, Space checks the
 * check box, Enter follows a link or presses the button, and what they
 * did is said in the status line. Escape ends it. */
#include "wine_ia2.h"

#include <stddef.h>
#include <stdio.h>
#include <wchar.h>

HWND g_window;
node *g_focus;
extern IA2TextSegment g_inserted, g_removed;

enum {
	ROOT = 1, DOC, H1, H1_T, NAV, HOME, HOME_T, PARA, PARA_T1, APPLES, APPLES_T, PARA_T2, LIST, ITEM1, ITEM1_T,
	ITEM2, ITEM2_T, H2, H2_T, FIELD, CHECK, SEND, STATUS, STATUS_T, TABLE, ROW1, HEAD1, HEAD2, ROW2, CELL1, CELL2,
	COUNT
};
static node g_nodes[COUNT];
static const int g_tab_order[] = {HOME, APPLES, FIELD, CHECK, SEND};

node *node_by_uid(LONG uid) {
	return uid > 0 && uid < COUNT ? &g_nodes[uid] : NULL;
}

node *table_cell(node *table, int row, int column) {
	return table && row >= 0 && row < table->n && column >= 0 && column < table->children[row]->n ? table->children[row]->children[column] : NULL;
}

static node *make(int uid, int parent, LONG role, LONG ia2_role, LONG states, const wchar_t *name, const wchar_t *attributes, const wchar_t *text) {
	node *n = &g_nodes[uid];
	n->uid = uid, n->role = role, n->ia2_role = ia2_role, n->states = states, n->name = name, n->attributes = attributes;
	n->row = n->column = -1;
	n->has_text = role != ROLE_SYSTEM_CLIENT && role != ROLE_SYSTEM_TABLE && role != ROLE_SYSTEM_ROW && role != ROLE_SYSTEM_CHECKBUTTON && role != ROLE_SYSTEM_PUSHBUTTON;
	if (text) {
		wcsncpy(n->text, text, TEXT_ROOM - 1);
	}
	if (parent) {
		n->parent = &g_nodes[parent];
		n->parent->children[n->parent->n++] = n;
	}
	node_init_com(n);
	return n;
}

static void build(void) {
	const LONG read_only = STATE_SYSTEM_READONLY, link = STATE_SYSTEM_LINKED | STATE_SYSTEM_FOCUSABLE;
	make(ROOT, 0, ROLE_SYSTEM_CLIENT, 0, 0, NULL, NULL, NULL);
	make(DOC, ROOT, ROLE_SYSTEM_DOCUMENT, 0, read_only | STATE_SYSTEM_FOCUSABLE, L"Fruit Shop", L"tag:body;", NULL);
	make(H1, DOC, ROLE_SYSTEM_GROUPING, IA2_ROLE_HEADING, read_only, L"Fruit Shop", L"level:1;tag:h1;", NULL);
	make(H1_T, H1, ROLE_SYSTEM_STATICTEXT, 0, read_only, NULL, NULL, L"Fruit Shop");
	make(NAV, DOC, ROLE_SYSTEM_GROUPING, IA2_ROLE_LANDMARK, read_only, L"Site", L"xml-roles:navigation;tag:nav;", NULL);
	make(HOME, NAV, ROLE_SYSTEM_LINK, 0, link, L"Home", L"tag:a;", NULL)->target = L"https://shop.example/";
	make(HOME_T, HOME, ROLE_SYSTEM_STATICTEXT, 0, read_only, NULL, NULL, L"Home");
	make(PARA, DOC, ROLE_SYSTEM_GROUPING, IA2_ROLE_PARAGRAPH, read_only, NULL, L"tag:p;", NULL);
	make(PARA_T1, PARA, ROLE_SYSTEM_STATICTEXT, 0, read_only, NULL, NULL, L"Fresh ");
	make(APPLES, PARA, ROLE_SYSTEM_LINK, 0, link, L"apples", L"tag:a;", NULL)->target = L"https://shop.example/apples";
	make(APPLES_T, APPLES, ROLE_SYSTEM_STATICTEXT, 0, read_only, NULL, NULL, L"apples");
	make(PARA_T2, PARA, ROLE_SYSTEM_STATICTEXT, 0, read_only, NULL, NULL, L" every day.");
	make(LIST, DOC, ROLE_SYSTEM_LIST, 0, read_only, NULL, L"tag:ul;", NULL);
	make(ITEM1, LIST, ROLE_SYSTEM_LISTITEM, 0, read_only, NULL, L"tag:li;", NULL);
	make(ITEM1_T, ITEM1, ROLE_SYSTEM_STATICTEXT, 0, read_only, NULL, NULL, L"Apples, 2 euros");
	make(ITEM2, LIST, ROLE_SYSTEM_LISTITEM, 0, read_only, NULL, L"tag:li;", NULL);
	make(ITEM2_T, ITEM2, ROLE_SYSTEM_STATICTEXT, 0, read_only, NULL, NULL, L"Pears, 3 euros");
	make(H2, DOC, ROLE_SYSTEM_GROUPING, IA2_ROLE_HEADING, read_only, L"Order", L"level:2;tag:h2;", NULL);
	make(H2_T, H2, ROLE_SYSTEM_STATICTEXT, 0, read_only, NULL, NULL, L"Order");
	node *field = make(FIELD, DOC, ROLE_SYSTEM_TEXT, 0, STATE_SYSTEM_FOCUSABLE, L"Name", L"tag:input;text-input-type:text;", L"Ada");
	field->ia2_states = IA2_STATE_EDITABLE | IA2_STATE_SINGLE_LINE, field->caret = 3;
	make(CHECK, DOC, ROLE_SYSTEM_CHECKBUTTON, 0, STATE_SYSTEM_FOCUSABLE, L"Gift wrap", L"tag:input;", NULL);
	make(SEND, DOC, ROLE_SYSTEM_PUSHBUTTON, 0, STATE_SYSTEM_FOCUSABLE, L"Send", L"tag:button;", NULL);
	make(STATUS, DOC, ROLE_SYSTEM_GROUPING, IA2_ROLE_PARAGRAPH, read_only, NULL, L"tag:p;live:polite;container-live:polite;", NULL);
	make(STATUS_T, STATUS, ROLE_SYSTEM_STATICTEXT, 0, read_only, NULL, NULL, L"Nothing sent yet.");
	make(TABLE, DOC, ROLE_SYSTEM_TABLE, 0, read_only, L"Prices", L"tag:table;", NULL);
	make(ROW1, TABLE, ROLE_SYSTEM_ROW, 0, read_only, NULL, L"tag:tr;", NULL);
	make(HEAD1, ROW1, ROLE_SYSTEM_COLUMNHEADER, 0, read_only, NULL, L"tag:th;", L"Fruit");
	make(HEAD2, ROW1, ROLE_SYSTEM_COLUMNHEADER, 0, read_only, NULL, L"tag:th;", L"Price");
	make(ROW2, TABLE, ROLE_SYSTEM_ROW, 0, read_only, NULL, L"tag:tr;", NULL);
	make(CELL1, ROW2, ROLE_SYSTEM_CELL, 0, read_only, NULL, L"tag:td;", L"Apples");
	make(CELL2, ROW2, ROLE_SYSTEM_CELL, 0, read_only, NULL, L"tag:td;", L"2 euros");
	for (int row = 0; row < 2; row++) {
		for (int column = 0; column < 2; column++) {
			node *cell = table_cell(&g_nodes[TABLE], row, column);
			cell->row = row, cell->column = column;
		}
	}
}

/* Each object a line of the window, in the order of the page; an object inside a text on its line. */
RECT node_area(node *n) {
	RECT r;
	GetClientRect(g_window, &r);
	if (n->uid > DOC) {
		node *line = n;
		while (line->parent && line->parent->uid > DOC && line->parent->has_text && line->parent->role != ROLE_SYSTEM_LIST) {
			line = line->parent;
		}
		r = (RECT){10, 4 + (line->uid - H1) * 14, 600, 4 + (line->uid - H1) * 14 + 14};
	}
	MapWindowPoints(g_window, NULL, (POINT *)&r, 2);
	return r;
}

static void tell(DWORD event, node *n) {
	NotifyWinEvent(event, g_window, OBJID_CLIENT, -n->uid);
}

void node_focus(node *n) {
	g_focus = n;
	tell(EVENT_OBJECT_FOCUS, n);
}

static void set_segment(IA2TextSegment *s, const wchar_t *text, LONG start) {
	SysFreeString(s->text);
	s->text = SysAllocString(text), s->start = start, s->end = start + (LONG)wcslen(text);
}

/* The status line says something new: its old text taken out, the new put in, and the live region told. */
static void status(const wchar_t *said) {
	node *line = &g_nodes[STATUS_T];
	set_segment(&g_removed, line->text, 0);
	wcsncpy(line->text, said, TEXT_ROOM - 1);
	set_segment(&g_inserted, line->text, 0);
	tell(IA2_EVENT_TEXT_REMOVED, &g_nodes[STATUS]);
	tell(IA2_EVENT_TEXT_INSERTED, &g_nodes[STATUS]);
	tell(EVENT_OBJECT_LIVEREGIONCHANGED, &g_nodes[STATUS]);
}

/* More put at the end of the status line, told at once after what was put before it, as a chat page puts two
 * messages in one go: a browser keeps only the last change, so the first is read as it is told or never. */
static void status_more(const wchar_t *more) {
	node *line = &g_nodes[STATUS_T];
	size_t had = wcslen(line->text);
	if (had + wcslen(more) >= TEXT_ROOM) {
		return;
	}
	wcscat(line->text, more);
	set_segment(&g_inserted, more, (LONG)had);
	tell(IA2_EVENT_TEXT_INSERTED, &g_nodes[STATUS]);
	tell(EVENT_OBJECT_LIVEREGIONCHANGED, &g_nodes[STATUS]);
}

int node_activate(node *n) {
	wchar_t said[TEXT_ROOM];
	if (n->role == ROLE_SYSTEM_LINK) {
		swprintf(said, TEXT_ROOM, L"Opened %ls.", n->name);
		status(said);
	} else if (n->role == ROLE_SYSTEM_CHECKBUTTON) {
		n->states ^= STATE_SYSTEM_CHECKED;
		tell(EVENT_OBJECT_STATECHANGE, n);
	} else if (n->role == ROLE_SYSTEM_PUSHBUTTON) {
		swprintf(said, TEXT_ROOM, L"Sent an order for %ls.", g_nodes[FIELD].text);
		status(said);
		status_more(L" It comes tomorrow.");
	} else {
		return 0;
	}
	return 1;
}

int field_insert(node *n, LONG offset, const wchar_t *text) {
	size_t length = wcslen(n->text), more = wcslen(text);
	if (!(n->ia2_states & IA2_STATE_EDITABLE) || offset < 0 || (size_t)offset > length || length + more >= TEXT_ROOM) {
		return 0;
	}
	wmemmove(n->text + offset + more, n->text + offset, length - offset + 1);
	wmemcpy(n->text + offset, text, more);
	set_segment(&g_inserted, text, offset);
	n->caret = offset + (LONG)more;
	tell(IA2_EVENT_TEXT_INSERTED, n);
	tell(IA2_EVENT_TEXT_CARET_MOVED, n);
	return 1;
}

int field_delete(node *n, LONG start, LONG end) {
	LONG length = (LONG)wcslen(n->text);
	if (!(n->ia2_states & IA2_STATE_EDITABLE) || start < 0 || end > length || start >= end) {
		return 0;
	}
	wchar_t gone[TEXT_ROOM];
	wcsncpy(gone, n->text + start, end - start);
	gone[end - start] = 0;
	set_segment(&g_removed, gone, start);
	wmemmove(n->text + start, n->text + end, length - end + 1);
	n->caret = start;
	tell(IA2_EVENT_TEXT_REMOVED, n);
	tell(IA2_EVENT_TEXT_CARET_MOVED, n);
	return 1;
}

/* The table (IAccessibleTable2): its size and its cells. */
#define TABLE_OF(self) NODE_OF(self, table)
static HRESULT STDMETHODCALLTYPE b_query(IAccessibleTable2 *self, REFIID iid, void **out) {
	return IAccessible2_QueryInterface(&TABLE_OF(self)->a2, iid, out);
}
static ULONG STDMETHODCALLTYPE b_add_ref(IAccessibleTable2 *self) {
	(void)self;
	return 2;
}
static ULONG STDMETHODCALLTYPE b_release(IAccessibleTable2 *self) {
	(void)self;
	return 1;
}
static HRESULT STDMETHODCALLTYPE b_cell_at(IAccessibleTable2 *self, LONG row, LONG column, IUnknown **out) {
	node *cell = table_cell(TABLE_OF(self), row, column);
	*out = cell ? (IUnknown *)&cell->a2 : NULL;
	return cell ? S_OK : E_INVALIDARG;
}
static HRESULT STDMETHODCALLTYPE b_none(IAccessibleTable2 *self, IUnknown **out) {
	(void)self;
	*out = NULL;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE b_description(IAccessibleTable2 *self, LONG at, BSTR *out) {
	(void)self, (void)at;
	*out = NULL;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE b_columns(IAccessibleTable2 *self, LONG *count) {
	*count = TABLE_OF(self)->children[0]->n;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE b_rows(IAccessibleTable2 *self, LONG *count) {
	*count = TABLE_OF(self)->n;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE b_zero(IAccessibleTable2 *self, LONG *count) {
	(void)self;
	*count = 0;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE b_selected_cells(IAccessibleTable2 *self, IUnknown ***cells, LONG *count) {
	(void)self;
	*cells = NULL, *count = 0;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE b_selected(IAccessibleTable2 *self, LONG **which, LONG *count) {
	(void)self;
	*which = NULL, *count = 0;
	return S_FALSE;
}
static HRESULT STDMETHODCALLTYPE b_is_selected(IAccessibleTable2 *self, LONG at, boolean *selected) {
	(void)self, (void)at;
	*selected = FALSE;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE b_select(IAccessibleTable2 *self, LONG at) {
	(void)self, (void)at;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE b_model_change(IAccessibleTable2 *self, IA2TableModelChange *change) {
	(void)self, (void)change;
	return E_NOTIMPL;
}
static IAccessibleTable2Vtbl table_vtbl = {
	b_query, b_add_ref, b_release, b_cell_at, b_none, b_description, b_columns, b_rows, b_zero, b_zero, b_zero,
	b_description, b_selected_cells, b_selected, b_selected, b_none, b_is_selected, b_is_selected, b_select,
	b_select, b_select, b_select, b_model_change,
};

/* The field's text written (IAccessibleEditableText): put in and taken out. */
#define EDIT_OF(self) NODE_OF(self, et)
static HRESULT STDMETHODCALLTYPE e_query(IAccessibleEditableText *self, REFIID iid, void **out) {
	return IAccessible2_QueryInterface(&EDIT_OF(self)->a2, iid, out);
}
static ULONG STDMETHODCALLTYPE e_add_ref(IAccessibleEditableText *self) {
	(void)self;
	return 2;
}
static ULONG STDMETHODCALLTYPE e_release(IAccessibleEditableText *self) {
	(void)self;
	return 1;
}
static HRESULT STDMETHODCALLTYPE e_range(IAccessibleEditableText *self, LONG start, LONG end) {
	(void)self, (void)start, (void)end;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE e_delete(IAccessibleEditableText *self, LONG start, LONG end) {
	return field_delete(EDIT_OF(self), start, end) ? S_OK : E_INVALIDARG;
}
static HRESULT STDMETHODCALLTYPE e_insert(IAccessibleEditableText *self, LONG offset, BSTR *text) {
	return text && *text && field_insert(EDIT_OF(self), offset, *text) ? S_OK : E_INVALIDARG;
}
static HRESULT STDMETHODCALLTYPE e_paste(IAccessibleEditableText *self, LONG offset) {
	(void)self, (void)offset;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE e_replace(IAccessibleEditableText *self, LONG start, LONG end, BSTR *text) {
	return field_delete(EDIT_OF(self), start, end) && e_insert(self, start, text) == S_OK ? S_OK : E_INVALIDARG;
}
static HRESULT STDMETHODCALLTYPE e_attributes(IAccessibleEditableText *self, LONG start, LONG end, BSTR *attributes) {
	(void)self, (void)start, (void)end, (void)attributes;
	return E_NOTIMPL;
}
static IAccessibleEditableTextVtbl edit_vtbl = {e_query, e_add_ref, e_release, e_range, e_delete, e_insert, e_range, e_paste, e_replace, e_attributes};

static int tab_place(void) {
	for (int i = 0; i < (int)ARRAYSIZE(g_tab_order); i++) {
		if (g_focus == &g_nodes[g_tab_order[i]]) {
			return i;
		}
	}
	return -1;
}

static void key(WPARAM vk) {
	node *field = &g_nodes[FIELD];
	int count = (int)ARRAYSIZE(g_tab_order), at = tab_place();
	if (vk == VK_TAB) {
		int back = GetKeyState(VK_SHIFT) < 0;
		at = at < 0 ? (back ? count - 1 : 0) : (at + (back ? count - 1 : 1)) % count;
		node_focus(&g_nodes[g_tab_order[at]]);
	} else if (vk == VK_RETURN && g_focus && g_focus != field) {
		node_activate(g_focus);
	} else if (vk == VK_SPACE && g_focus == &g_nodes[CHECK]) {
		node_activate(g_focus);
	} else if (g_focus == field && (vk == VK_LEFT || vk == VK_RIGHT || vk == VK_HOME || vk == VK_END)) {
		LONG length = (LONG)wcslen(field->text);
		field->caret = vk == VK_HOME ? 0 : vk == VK_END ? length : field->caret + (vk == VK_LEFT ? -1 : 1);
		field->caret = field->caret < 0 ? 0 : field->caret > length ? length : field->caret;
		tell(IA2_EVENT_TEXT_CARET_MOVED, field);
	} else if (g_focus == field && vk == VK_BACK) {
		field_delete(field, field->caret - 1, field->caret);
	} else if (vk == VK_ESCAPE) {
		DestroyWindow(g_window);
	}
}

static LRESULT CALLBACK proc(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	switch (message) {
	case WM_GETOBJECT:
		if ((LONG)lp == OBJID_CLIENT) {
			return LresultFromObject(&IID_IAccessible, wp, (IUnknown *)&g_nodes[ROOT].a2);
		}
		break;
	case WM_KEYDOWN:
		key(wp);
		return 0;
	case WM_CHAR:
		if (g_focus == &g_nodes[FIELD] && wp >= L' ') {
			wchar_t typed[2] = {(wchar_t)wp, 0};
			field_insert(g_focus, g_focus->caret, typed);
		}
		return 0;
	case WM_TIMER:
		KillTimer(w, 1);
		tell(IA2_EVENT_DOCUMENT_LOAD_COMPLETE, &g_nodes[DOC]);
		node_focus(&g_nodes[DOC]);
		return 0;
	case WM_DESTROY:
		PostQuitMessage(0);
		return 0;
	}
	return DefWindowProcW(w, message, wp, lp);
}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE previous, PWSTR line, int show) {
	(void)previous, (void)line;
	CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
	build();
	for (int i = 1; i < COUNT; i++) {
		g_nodes[i].table.lpVtbl = &table_vtbl;
		g_nodes[i].et.lpVtbl = &edit_vtbl;
	}
	g_focus = &g_nodes[DOC];
	WNDCLASSW c = {0};
	c.lpfnWndProc = proc, c.hInstance = instance, c.lpszClassName = L"AuriIa2Page";
	c.hCursor = LoadCursor(NULL, IDC_ARROW), c.hbrBackground = (HBRUSH)(COLOR_WINDOW + 1);
	RegisterClassW(&c);
	g_window = CreateWindowW(L"AuriIa2Page", L"Fruit Shop - Auri Browser", WS_OVERLAPPEDWINDOW, 40, 40, 640, 480, NULL, NULL, instance, NULL);
	ShowWindow(g_window, show);
	SetForegroundWindow(g_window);
	SetFocus(g_window);
	/* The page tells it has loaded and where the focus is once the host may hear it. */
	SetTimer(g_window, 1, 1500, NULL);
	MSG m;
	while (GetMessageW(&m, NULL, 0, 0) > 0) {
		TranslateMessage(&m);
		DispatchMessageW(&m);
	}
	CoUninitialize();
	return 0;
}
