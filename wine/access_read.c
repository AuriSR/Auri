/*
 * What a Windows program's controls are, read as NVDA reads Windows' own
 * controls when they say little through MSAA: by their class, their style
 * and the messages each class answers. Wine's MSAA gives the standard
 * controls as "client" objects without a name (Wine 11), so nothing is
 * asked of it here.
 *
 * Messages whose answer is a string (WM_GETTEXT, LB_GETTEXT, CB_GETLBTEXT)
 * Wine carries from process to process (the last two as long as the
 * program says, so into memory no write passes the end of: access_list.c);
 * those of the common controls
 * (list views, trees, tab lists, headers) it does not: see access_remote.c.
 *
 * A password field's text is never read.
 */
#include "access.h"

#include <commctrl.h>
#include <string.h>
#include <wchar.h>

LRESULT access_ask(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	DWORD_PTR answer = 0;
	if (!SendMessageTimeoutW(w, message, wp, lp, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, &answer)) {
		return -1;
	}
	return (LRESULT)answer;
}

static int class_is(HWND w, const wchar_t *name) {
	return access_class_is(w, name);
}

static void window_text(HWND w, wchar_t *out, int room) {
	out[0] = 0;
	DWORD_PTR got = 0;
	SendMessageTimeoutW(w, WM_GETTEXT, (WPARAM)room, (LPARAM)out, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, &got);
	out[room - 1] = 0;
}

/* A label's text without its & marks, and its access key ("Alt+N") when it has one. */
static void unmark(const wchar_t *text, wchar_t *out, int room, wchar_t *shortcut, int shortcut_room) {
	int n = 0;
	for (const wchar_t *c = text; *c && n < room - 1; c++) {
		if (*c == L'&' && c[1] == L'&') {
			out[n++] = L'&';
			c++;
		} else if (*c == L'&' && c[1]) {
			if (shortcut && !shortcut[0]) {
				_snwprintf(shortcut, shortcut_room, L"Alt+%lc", (wint_t)towupper(c[1]));
				shortcut[shortcut_room - 1] = 0;
			}
		} else {
			out[n++] = *c;
		}
	}
	out[n] = 0;
}

static int is_text_static(HWND w);

/* A SysLink control's text without the marks of its links (`<a href="…">`, `</a>`), which it does not show. */
static void without_link_marks(wchar_t *text) {
	wchar_t *out = text;
	for (const wchar_t *c = text; *c;) {
		int opens = c[0] == L'<' && (c[1] == L'a' || c[1] == L'A') && (c[2] == L'>' || c[2] == L' ' || c[2] == L'\t' || c[2] == L'\r' || c[2] == L'\n');
		int closes = c[0] == L'<' && c[1] == L'/' && (c[2] == L'a' || c[2] == L'A') && c[3] == L'>';
		const wchar_t *end = opens || closes ? wcschr(c, L'>') : NULL;
		if (end) {
			c = end + 1;
		} else {
			*out++ = *c++;
		}
	}
	*out = 0;
}

/* A control that has no text of its own is named by the label before it, as Windows names it. */
static void label_before(HWND w, wchar_t *name, wchar_t *shortcut) {
	for (HWND before = GetWindow(w, GW_HWNDPREV); before; before = GetWindow(before, GW_HWNDPREV)) {
		if (!IsWindowVisible(before)) {
			continue;
		}
		if (is_text_static(before)) {
			wchar_t text[ACCESS_TEXT];
			window_text(before, text, ACCESS_TEXT);
			unmark(text, name, ACCESS_TEXT, shortcut, 32);
		}
		return;
	}
}

/* A static control that shows text, not a picture. */
static int is_text_static(HWND w) {
	LONG type = GetWindowLongW(w, GWL_STYLE) & SS_TYPEMASK;
	return class_is(w, L"Static") && (type <= SS_RIGHT || type == SS_SIMPLE || type == SS_LEFTNOWORDWRAP);
}

/* A control with no text of its own, that the label before it names (label_before). */
static int named_by_label(HWND w) {
	if (access_is_rich_edit(w)) {
		return 1;
	}
	static const wchar_t *const kinds[] = {L"Edit", L"ListBox", L"ComboLBox", L"ComboBox", WC_LISTVIEWW,
		WC_TREEVIEWW, WC_TABCONTROLW, TRACKBAR_CLASSW, PROGRESS_CLASSW, UPDOWN_CLASSW};
	for (size_t i = 0; i < ARRAYSIZE(kinds); i++) {
		if (class_is(w, kinds[i])) {
			return 1;
		}
	}
	return 0;
}

/* A group box's description, as NVDA has it: the text after it (past a picture), unless that names the control after it. */
static void box_description(HWND box, wchar_t *out) {
	HWND next = GetWindow(box, GW_HWNDNEXT);
	if (next && class_is(next, L"Static") && !is_text_static(next)) {
		next = GetWindow(next, GW_HWNDNEXT);
	}
	if (!next || !IsWindowVisible(next) || !is_text_static(next)) {
		return;
	}
	HWND after = GetWindow(next, GW_HWNDNEXT);
	if (!after || named_by_label(after)) {
		return;
	}
	wchar_t text[ACCESS_TEXT];
	window_text(next, text, ACCESS_TEXT);
	unmark(text, out, ACCESS_TEXT, NULL, 0);
}

static int64_t tree_next(HWND w, UINT how, int64_t item);

int64_t access_tree_next(HWND w, UINT how, int64_t item) {
	return tree_next(w, how, item);
}

static int64_t tree_next(HWND w, UINT how, int64_t item) {
	LRESULT next = access_ask(w, TVM_GETNEXTITEM, how, (LPARAM)item);
	return next == -1 ? 0 : (int64_t)next;
}

static int is_list_box(HWND w) {
	return class_is(w, L"ListBox") || class_is(w, L"ComboLBox");
}

int access_is_program_window(HWND w) {
	if (!w || !IsWindow(w) || w == GetDesktopWindow()) {
		return 0;
	}
	DWORD pid = 0;
	GetWindowThreadProcessId(w, &pid);
	return pid != GetCurrentProcessId() && !class_is(w, L"#32769") && !class_is(w, L"Shell_TrayWnd");
}

HWND access_thread_focus(HWND w) {
	GUITHREADINFO info = {sizeof(info)};
	return GetGUIThreadInfo(GetWindowThreadProcessId(w, NULL), &info) ? info.hwndFocus : NULL;
}

static void read_window(HWND w, access_snapshot *s) {
	LONG style = GetWindowLongW(w, GWL_STYLE);
	wchar_t text[ACCESS_TEXT];
	access_class(w, s->kind, ARRAYSIZE(s->kind));
	s->top_level = !access_parent_window(w);
	s->role = s->top_level ? (class_is(w, L"#32770") ? ROLE_DIALOG : ROLE_WINDOW) : ROLE_PANE;
	int labelled = 0, text_is_name = 1;
	if (class_is(w, L"Button")) {
		LONG type = style & BS_TYPEMASK;
		LRESULT check = access_ask(w, BM_GETCHECK, 0, 0);
		if (type == BS_CHECKBOX || type == BS_AUTOCHECKBOX || type == BS_3STATE || type == BS_AUTO3STATE) {
			s->role = ROLE_CHECK_BOX;
		} else if (type == BS_RADIOBUTTON || type == BS_AUTORADIOBUTTON) {
			s->role = ROLE_RADIO_BUTTON;
			access_radio_place(w, &s->position, &s->count);
		} else if (type == BS_GROUPBOX) {
			s->role = ROLE_GROUPING;
			box_description(w, s->description);
		} else {
			s->role = ROLE_BUTTON;
			/* A split button opens a menu of more from its arrow. */
			if (type == BS_SPLITBUTTON || type == BS_DEFSPLITBUTTON) {
				s->states |= STATE_HAS_POPUP;
			}
			if (type == BS_DEFPUSHBUTTON || type == BS_DEFSPLITBUTTON || type == BS_DEFCOMMANDLINK) {
				s->states |= STATE_DEFAULT;
			}
			if (access_ask(w, BM_GETSTATE, 0, 0) & BST_PUSHED) {
				s->states |= STATE_PRESSED;
			}
		}
		if (s->role == ROLE_CHECK_BOX || s->role == ROLE_RADIO_BUTTON) {
			s->states |= STATE_CHECKABLE | (check == BST_CHECKED ? STATE_CHECKED : 0) | (check == BST_INDETERMINATE ? STATE_MIXED : 0);
		}
	} else if (access_is_entry(w)) {
		s->role = access_is_password(w) ? ROLE_PASSWORD_ENTRY : ROLE_ENTRY;
		s->states |= (style & ES_READONLY) ? STATE_READ_ONLY : STATE_EDITABLE;
		s->states |= (style & ES_MULTILINE) ? STATE_MULTI_LINE : 0;
		labelled = 1, text_is_name = 0;
	} else if (class_is(w, L"Static")) {
		LONG type = style & SS_TYPEMASK;
		s->role = (type == SS_ICON || type == SS_BITMAP || type == SS_ENHMETAFILE) ? ROLE_IMAGE : ROLE_LABEL;
		/* An etched line is a separator, as NVDA has it. */
		if (type == SS_ETCHEDHORZ || type == SS_ETCHEDVERT) {
			s->role = ROLE_SEPARATOR, text_is_name = 0;
		}
	} else if (is_list_box(w)) {
		s->role = ROLE_LIST;
		s->states |= (style & (LBS_MULTIPLESEL | LBS_EXTENDEDSEL)) ? STATE_MULTI_SELECTABLE : 0;
		labelled = 1, text_is_name = 0;
	} else if (class_is(w, L"ComboBox")) {
		s->role = ROLE_COMBO_BOX;
		s->states |= STATE_HAS_POPUP | (access_ask(w, CB_GETDROPPEDSTATE, 0, 0) > 0 ? STATE_EXPANDED : STATE_COLLAPSED);
		access_combo_choice(w, s->value, ACCESS_TEXT);
		labelled = 1, text_is_name = 0;
	} else if (class_is(w, WC_LISTVIEWW)) {
		s->role = ROLE_LIST;
		s->states |= (style & LVS_SINGLESEL) ? 0 : STATE_MULTI_SELECTABLE;
		labelled = 1, text_is_name = 0;
	} else if (class_is(w, WC_TREEVIEWW)) {
		s->role = ROLE_TREE, labelled = 1, text_is_name = 0;
	} else if (class_is(w, WC_TABCONTROLW)) {
		s->role = ROLE_TAB_LIST, labelled = 1, text_is_name = 0;
	} else if (class_is(w, TRACKBAR_CLASSW) || class_is(w, PROGRESS_CLASSW) || class_is(w, UPDOWN_CLASSW)) {
		s->has_range = 1;
		if (class_is(w, TRACKBAR_CLASSW)) {
			s->role = ROLE_SLIDER;
			s->current = (int32_t)access_ask(w, TBM_GETPOS, 0, 0), s->minimum = (int32_t)access_ask(w, TBM_GETRANGEMIN, 0, 0), s->maximum = (int32_t)access_ask(w, TBM_GETRANGEMAX, 0, 0);
		} else if (class_is(w, PROGRESS_CLASSW)) {
			s->role = ROLE_PROGRESS_BAR;
			s->current = (int32_t)access_ask(w, PBM_GETPOS, 0, 0), s->minimum = (int32_t)access_ask(w, PBM_GETRANGE, TRUE, 0), s->maximum = (int32_t)access_ask(w, PBM_GETRANGE, FALSE, 0);
		} else {
			s->role = ROLE_SPIN_BUTTON;
			LRESULT range = access_ask(w, UDM_GETRANGE, 0, 0);
			s->current = (int32_t)access_ask(w, UDM_GETPOS32, 0, 0), s->minimum = (short)HIWORD(range), s->maximum = (short)LOWORD(range);
		}
		labelled = 1, text_is_name = 0;
	} else if (class_is(w, L"ScrollBar")) {
		s->role = ROLE_SCROLL_BAR, text_is_name = 0;
	} else if (class_is(w, STATUSCLASSNAMEW)) {
		/* Its text: that of all its parts, as NVDA reads a status bar. */
		s->role = ROLE_STATUS_BAR, text_is_name = 0;
		access_status_text(w, s->name, ACCESS_TEXT);
	} else if (class_is(w, TOOLBARCLASSNAMEW)) {
		s->role = ROLE_TOOL_BAR;
	} else if (class_is(w, WC_LINK)) {
		s->role = ROLE_LINK;
	} else if (access_is_page(w)) {
		/* MSHTML's page: a document named by its title, read in browse mode from its copy (doc_walk_html.c). */
		int loaded;
		int32_t count;
		s->role = ROLE_DOCUMENT, text_is_name = 0;
		s->states |= STATE_READ_ONLY | STATE_FOCUSABLE;
		access_page_stamp(w, &loaded, &count, s->name, ACCESS_TEXT);
	} else if (class_is(w, L"Shell DocObject View") || class_is(w, L"Shell Embedding")) {
		/* What holds the page in Internet Explorer's window and in a program that embeds the web browser control,
		 * named after its class. */
		text_is_name = 0;
	} else if (class_is(w, TOOLTIPS_CLASSW)) {
		/* A balloon tells something (NVDA's help balloon: a notification); a tool tip, what is under the pointer. */
		s->role = (style & TTS_BALLOON) ? ROLE_NOTIFICATION : ROLE_TOOLTIP;
	}
	/* A control of a class of its own that shows a character for each one typed is a password field: its text is
	 * never read. */
	if (text_is_name && !access_known_control(w)) {
		LRESULT shown = access_ask(w, EM_GETPASSWORDCHAR, 0, 0);
		text_is_name = shown == 0 || shown == -1;
	}
	if (text_is_name) {
		window_text(w, text, ACCESS_TEXT);
		if (class_is(w, WC_LINK)) {
			without_link_marks(text);
		}
		if (s->top_level) {
			wcsncpy(s->name, text, ACCESS_TEXT - 1);
		} else {
			unmark(text, s->name, ACCESS_TEXT, s->shortcut, ARRAYSIZE(s->shortcut));
		}
	} else if (labelled) {
		label_before(w, s->name, s->shortcut);
	}
	if (!IsWindowVisible(w)) {
		s->states |= STATE_INVISIBLE;
	}
	if (!IsWindowEnabled(w)) {
		s->states |= STATE_UNAVAILABLE;
	}
	if ((style & WS_TABSTOP) || s->role == ROLE_LIST || s->role == ROLE_TREE || s->role == ROLE_ENTRY || s->role == ROLE_PASSWORD_ENTRY) {
		s->states |= STATE_FOCUSABLE;
	}
	if (access_thread_focus(w) == w) {
		s->states |= STATE_FOCUSED | STATE_FOCUSABLE;
	}
	s->children = -1;
	access_msaa_read_window(w, s);
	GetWindowRect(w, &s->area);
	/* A window that gives MSAA counts its children itself: they are not walked (thousands of calls to a grid's rows
	 * for a number). */
	if (!access_has_msaa(w) || s->children < 0) {
		s->children = access_children((access_object){w, 0}, NULL, 0);
	}
}

/* An item of a list, a tree or a tab list; false when there is no such item. */
static int read_item(HWND w, int64_t item, access_snapshot *s) {
	GetWindowRect(w, &s->area);
	HWND focus = access_thread_focus(w);
	int focused = 0, selected = 0;
	if (is_list_box(w)) {
		LRESULT count = access_ask(w, LB_GETCOUNT, 0, 0);
		if (item < 1 || item > count) {
			return 0;
		}
		LONG style = GetWindowLongW(w, GWL_STYLE);
		/* An owner-drawn list keeps no text unless it says it does. */
		if (!(style & (LBS_OWNERDRAWFIXED | LBS_OWNERDRAWVARIABLE)) || (style & LBS_HASSTRINGS)) {
			access_list_text(w, LB_GETTEXTLEN, LB_GETTEXT, (WPARAM)(item - 1), s->name, ACCESS_TEXT);
		}
		s->role = ROLE_LIST_ITEM, s->position = (uint32_t)item, s->count = (uint32_t)count;
		selected = access_ask(w, LB_GETSEL, item - 1, 0) > 0;
		focused = access_ask(w, LB_GETCARETINDEX, 0, 0) == item - 1;
	} else if (class_is(w, WC_LISTVIEWW)) {
		LRESULT count = access_ask(w, LVM_GETITEMCOUNT, 0, 0);
		remote r;
		if (item < 1 || item > count || !remote_open(w, &r)) {
			return 0;
		}
		list_view_text(&r, w, (int)item - 1, 0, s->name, ACCESS_TEXT);
		/* The other columns, each with its header, in its name: NVDA's name of a row of a list view. */
		HWND header = (HWND)access_ask(w, LVM_GETHEADER, 0, 0);
		LRESULT columns = header && header != (HWND)-1 ? access_ask(header, HDM_GETITEMCOUNT, 0, 0) : 1;
		for (int c = 1; c < columns && c < 32; c++) {
			wchar_t cell[256], head[128];
			list_view_text(&r, w, (int)item - 1, c, cell, ARRAYSIZE(cell));
			header_text(&r, header, c, head, ARRAYSIZE(head));
			if (!cell[0]) {
				continue;
			}
			size_t at = wcslen(s->name);
			_snwprintf(s->name + at, ACCESS_TEXT - at - 1, L"%ls%ls%ls%ls", at ? L"; " : L"", head, head[0] ? L": " : L"", cell);
		}
		remote_close(&r);
		s->role = ROLE_LIST_ITEM, s->position = (uint32_t)item, s->count = (uint32_t)count;
		LRESULT state = access_ask(w, LVM_GETITEMSTATE, item - 1, LVIS_SELECTED | LVIS_FOCUSED);
		selected = state > 0 && (state & LVIS_SELECTED), focused = state > 0 && (state & LVIS_FOCUSED);
	} else if (class_is(w, WC_TREEVIEWW)) {
		remote r;
		UINT state = 0;
		int children = 0;
		if (!item || !remote_open(w, &r)) {
			return 0;
		}
		int ok = tree_item(&r, w, item, s->name, ACCESS_TEXT, &state, &children);
		remote_close(&r);
		if (!ok) {
			return 0;
		}
		s->role = ROLE_TREE_ITEM;
		s->level = 1;
		for (int64_t up = tree_next(w, TVGN_PARENT, item); up && s->level < 64; up = tree_next(w, TVGN_PARENT, up)) {
			s->level++;
		}
		for (int64_t before = item; before && s->position < 100000; before = tree_next(w, TVGN_PREVIOUS, before)) {
			s->position++;
		}
		s->count = s->position;
		for (int64_t after = tree_next(w, TVGN_NEXT, item); after && s->count < 100000; after = tree_next(w, TVGN_NEXT, after)) {
			s->count++;
		}
		if (children) {
			s->states |= (state & TVIS_EXPANDED) ? STATE_EXPANDED : STATE_COLLAPSED;
		}
		/* Of a tree with check boxes: its state image, 1 not checked, 2 checked, 3 partly. */
		UINT image = (state & TVIS_STATEIMAGEMASK) >> 12;
		if ((GetWindowLongW(w, GWL_STYLE) & TVS_CHECKBOXES) && image >= 1 && image <= 3) {
			s->states |= STATE_CHECKABLE | (image == 2 ? STATE_CHECKED : 0) | (image == 3 ? STATE_MIXED : 0);
		}
		selected = (state & TVIS_SELECTED) != 0;
		focused = tree_next(w, TVGN_CARET, 0) == item;
	} else if (class_is(w, STATUSCLASSNAMEW)) {
		int count = access_status_parts(w);
		remote r;
		if (item < 1 || item > count || !remote_open(w, &r)) {
			return 0;
		}
		status_text(&r, w, (int)item - 1, s->name, ACCESS_TEXT);
		remote_close(&r);
		s->role = ROLE_LABEL, s->position = (uint32_t)item, s->count = (uint32_t)count;
		access_class(w, s->kind, ARRAYSIZE(s->kind));
		access_item_area(w, item, &s->area);
		return 1;
	} else if (class_is(w, WC_TABCONTROLW)) {
		LRESULT count = access_ask(w, TCM_GETITEMCOUNT, 0, 0);
		remote r;
		if (item < 1 || item > count || !remote_open(w, &r)) {
			return 0;
		}
		/* Its text without its & mark, which gives its access key, as Windows names a tab. */
		wchar_t text[ACCESS_TEXT];
		tab_text(&r, w, (int)item - 1, text, ACCESS_TEXT);
		remote_close(&r);
		unmark(text, s->name, ACCESS_TEXT, s->shortcut, ARRAYSIZE(s->shortcut));
		s->role = ROLE_TAB, s->position = (uint32_t)item, s->count = (uint32_t)count;
		selected = access_ask(w, TCM_GETCURSEL, 0, 0) == item - 1;
		focused = access_ask(w, TCM_GETCURFOCUS, 0, 0) == item - 1;
	} else {
		return 0;
	}
	/* Where the item itself is, when its control says. */
	access_item_area(w, item, &s->area);
	access_class(w, s->kind, ARRAYSIZE(s->kind));
	s->states |= STATE_SELECTABLE | STATE_FOCUSABLE | (selected ? STATE_SELECTED : 0) | (focused && focus == w ? STATE_FOCUSED : 0);
	if (!IsWindowEnabled(w)) {
		s->states |= STATE_UNAVAILABLE;
	}
	s->children = access_children((access_object){w, item}, NULL, 0);
	return 1;
}

int access_read(access_object o, access_snapshot *out) {
	memset(out, 0, sizeof(*out));
	if (!IsWindow(o.window)) {
		return 0;
	}
	if (access_is_menu(o)) {
		return access_menu_read(o, out);
	}
	if (access_is_msaa(o)) {
		return access_msaa_read(o, out);
	}
	if (o.item) {
		return read_item(o.window, o.item, out);
	}
	read_window(o.window, out);
	return 1;
}

access_object access_focus_of(HWND w) {
	/* A page of MSHTML's: where the focus is in it. */
	access_object o = {w, 0};
	if (access_page_focus(w, &o)) {
		return o;
	}
	if (access_msaa_focus(w, &o)) {
		return o;
	}
	if (is_list_box(w)) {
		LRESULT caret = access_ask(w, LB_GETCARETINDEX, 0, 0);
		o.item = caret >= 0 && caret < access_ask(w, LB_GETCOUNT, 0, 0) ? caret + 1 : 0;
	} else if (class_is(w, WC_LISTVIEWW)) {
		LRESULT item = access_ask(w, LVM_GETNEXTITEM, (WPARAM)-1, LVNI_FOCUSED);
		o.item = item >= 0 ? item + 1 : 0;
	} else if (class_is(w, WC_TREEVIEWW)) {
		o.item = tree_next(w, TVGN_CARET, 0);
	} else if (class_is(w, WC_TABCONTROLW)) {
		LRESULT tab = access_ask(w, TCM_GETCURFOCUS, 0, 0);
		o.item = tab >= 0 ? tab + 1 : 0;
	}
	return o;
}

int access_focus(HWND top, access_object *out) {
	/* In its menus, the item selected. */
	if (access_menu_focus(top, out)) {
		return 1;
	}
	HWND focus = access_thread_focus(top);
	if (!focus || !IsWindow(focus)) {
		return 0;
	}
	*out = access_focus_of(focus);
	return 1;
}

int access_is_page(HWND w) {
	return class_is(w, L"Internet Explorer_Server");
}

int access_is_list(HWND w) {
	return is_list_box(w);
}

int access_is_progress_bar(HWND w) {
	return class_is(w, L"msctls_progress32");
}

int access_has_items(HWND w) {
	return is_list_box(w) || class_is(w, L"SysListView32") || class_is(w, L"SysTreeView32") || class_is(w, L"SysTabControl32");
}

int access_is_combo(HWND w) {
	return class_is(w, L"ComboBox");
}
