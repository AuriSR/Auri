/*
 * What kind of control a window is, by its class as Windows' own controls
 * have it, and the facts of a few kinds that take more than one message:
 * a password field, a drop-down list that draws its own items, where a
 * radio button is in its group, the parts of a status bar.
 *
 * Classes are taken as the control they are made from: Windows Forms names
 * its controls `WindowsForms10.<class>.app.<...>`, ATL `ATL:<class>`, and
 * every version of the rich edit control is an edit control.
 */
#include "access.h"

#include <commctrl.h>
#include <string.h>
#include <wchar.h>

/* Edit controls under classes of their own (Delphi's, Visual Basic's, and others'), taken as the control they are
 * made from, as NVDA's window class map takes them. */
static const struct {
	const wchar_t *name, *as;
} g_made_from[] = {
	{L"TTntEdit.UnicodeClass", L"Edit"}, {L"TMaskEdit", L"Edit"}, {L"TTntMemo.UnicodeClass", L"Edit"}, {L"TRichEdit", L"RichEdit20"},
	{L"TRichViewEdit", L"Edit"}, {L"TInEdit.UnicodeClass", L"Edit"}, {L"TInEdit", L"Edit"}, {L"TEdit", L"Edit"}, {L"TFilenameEdit", L"Edit"},
	{L"TSpinEdit", L"Edit"}, {L"ThunderRT6TextBox", L"Edit"}, {L"TMemo", L"Edit"}, {L"TPasswordEdit", L"Edit"},
	{L"THppEdit.UnicodeClass", L"Edit"}, {L"TUnicodeTextEdit.UnicodeClass", L"Edit"}, {L"TTextEdit", L"Edit"}, {L"TPropInspEdit", L"Edit"},
	{L"TFilterbarEdit.UnicodeClass", L"Edit"}, {L"EditControl", L"Edit"}, {L"TNavigableTntMemo.UnicodeClass", L"Edit"},
	{L"TNavigableTntEdit.UnicodeClass", L"Edit"}, {L"TAltEdit.UnicodeClass", L"Edit"}, {L"TAltEdit", L"Edit"}, {L"TDefEdit", L"Edit"},
	{L"TRichEditViewer", L"RichEdit20"}, {L"WFMAINRE", L"RichEdit20"}, {L"TChatRichEdit", L"RichEdit20"}, {L"TAccessibleEdit", L"Edit"},
	{L"TskRichEdit.UnicodeClass", L"RichEdit20"}, {L"RichEdit20WPT", L"RichEdit20"}, {L"TChatRichEdit.UnicodeClass", L"RichEdit20"},
	{L"TMyRichEdit", L"RichEdit20"}, {L"TExRichEdit", L"RichEdit20"}, {L"RichTextWndClass", L"RichEdit20"}, {L"TSRichEdit", L"RichEdit20"},
	{L"TRxRichEdit", L"RichEdit20"}, {L"RICHEDIT60W_WLXPRIVATE", L"RICHEDIT50W"}, {L"TNumEdit", L"Edit"}, {L"TAccessibleRichEdit", L"RichEdit20"},
};

void access_class(HWND w, wchar_t *out, int room) {
	wchar_t raw[256] = L"";
	GetClassNameW(w, raw, ARRAYSIZE(raw));
	const wchar_t *from = raw;
	size_t length = wcslen(raw);
	if (!_wcsnicmp(raw, L"WindowsForms10.", 15)) {
		from = raw + 15;
		const wchar_t *dot = wcschr(from, L'.');
		length = dot ? (size_t)(dot - from) : wcslen(from);
	} else if (!_wcsnicmp(raw, L"ATL:", 4)) {
		from = raw + 4, length -= 4;
	}
	if (length >= (size_t)room) {
		length = (size_t)room - 1;
	}
	wmemcpy(out, from, length);
	out[length] = 0;
	for (size_t i = 0; i < ARRAYSIZE(g_made_from); i++) {
		if (!_wcsicmp(out, g_made_from[i].name)) {
			wcsncpy(out, g_made_from[i].as, (size_t)room - 1);
			out[room - 1] = 0;
			return;
		}
	}
}

int access_class_is(HWND w, const wchar_t *name) {
	wchar_t kind[64];
	access_class(w, kind, ARRAYSIZE(kind));
	return !_wcsicmp(kind, name);
}

static int class_starts(HWND w, const wchar_t *start) {
	wchar_t kind[64];
	access_class(w, kind, ARRAYSIZE(kind));
	return !_wcsnicmp(kind, start, wcslen(start));
}

int access_is_rich_edit(HWND w) {
	return class_starts(w, L"RichEdit");
}

int access_is_entry(HWND w) {
	return access_class_is(w, L"Edit") || access_is_rich_edit(w);
}

int access_is_password(HWND w) {
	if (!access_is_entry(w)) {
		return 0;
	}
	/* A field made a password by its style, or by the character it shows for each one typed. */
	if (GetWindowLongW(w, GWL_STYLE) & ES_PASSWORD) {
		return 1;
	}
	LRESULT shown = access_ask(w, EM_GETPASSWORDCHAR, 0, 0);
	return shown != 0 && shown != -1;
}

int access_known_control(HWND w) {
	static const wchar_t *const known[] = {L"Button", L"Edit", L"Static", L"ListBox", L"ComboLBox", L"ComboBox", WC_LISTVIEWW, WC_TREEVIEWW,
		WC_TABCONTROLW, TRACKBAR_CLASSW, PROGRESS_CLASSW, UPDOWN_CLASSW, L"ScrollBar", STATUSCLASSNAMEW, TOOLBARCLASSNAMEW, WC_LINK, L"#32770"};
	for (size_t i = 0; i < ARRAYSIZE(known); i++) {
		if (access_class_is(w, known[i])) {
			return 1;
		}
	}
	return access_is_rich_edit(w);
}

int64_t access_selection(HWND w) {
	/* Asked with room for both ends, which Wine carries between processes: past 65535 characters the answer's halves would not hold them. */
	DWORD start = 0, end = 0;
	DWORD_PTR packed = 0;
	if (!SendMessageTimeoutW(w, EM_GETSEL, (WPARAM)&start, (LPARAM)&end, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, &packed)) {
		return -1;
	}
	if (start == 0 && end == 0 && packed) {
		start = LOWORD(packed), end = HIWORD(packed);
	}
	return (int64_t)((uint64_t)start | ((uint64_t)end << 32));
}

int access_combo_draws_items(HWND w) {
	LONG style = GetWindowLongW(w, GWL_STYLE);
	return (style & (CBS_OWNERDRAWFIXED | CBS_OWNERDRAWVARIABLE)) && !(style & CBS_HASSTRINGS);
}

void access_combo_choice(HWND w, wchar_t *out, int room) {
	out[0] = 0;
	DWORD_PTR got = 0;
	if (access_combo_draws_items(w)) {
		/* Its items are what the program draws, not text: only the field it has, when it has one, is read. */
		HWND field = FindWindowExW(w, NULL, L"Edit", NULL);
		if (field) {
			SendMessageTimeoutW(field, WM_GETTEXT, (WPARAM)room, (LPARAM)out, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, &got);
		}
		out[room - 1] = 0;
		return;
	}
	LRESULT chosen = access_ask(w, CB_GETCURSEL, 0, 0);
	if ((GetWindowLongW(w, GWL_STYLE) & 3) == CBS_DROPDOWNLIST && chosen >= 0) {
		access_list_text(w, CB_GETLBTEXTLEN, CB_GETLBTEXT, (WPARAM)chosen, out, room);
	}
	if (!out[0]) {
		SendMessageTimeoutW(w, WM_GETTEXT, (WPARAM)room, (LPARAM)out, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, &got);
	}
	out[room - 1] = 0;
}

static int is_radio(HWND w) {
	LONG type = GetWindowLongW(w, GWL_STYLE) & BS_TYPEMASK;
	return access_class_is(w, L"Button") && (type == BS_RADIOBUTTON || type == BS_AUTORADIOBUTTON) && IsWindowVisible(w);
}

void access_radio_place(HWND w, uint32_t *position, uint32_t *count) {
	/* Its group: from the control that starts it (WS_GROUP) up to the next that starts one. */
	HWND first = w;
	for (int i = 0; i < 512 && !(GetWindowLongW(first, GWL_STYLE) & WS_GROUP); i++) {
		HWND before = GetWindow(first, GW_HWNDPREV);
		if (!before) {
			break;
		}
		first = before;
	}
	*position = *count = 0;
	for (HWND c = first; c && *count < 512; c = GetWindow(c, GW_HWNDNEXT)) {
		if (c != first && (GetWindowLongW(c, GWL_STYLE) & WS_GROUP)) {
			break;
		}
		if (is_radio(c)) {
			++*count;
			if (c == w) {
				*position = *count;
			}
		}
	}
	if (!*position || *count < 2) {
		*position = *count = 0;
	}
}

int access_status_parts(HWND w) {
	LRESULT parts = access_ask(w, SB_GETPARTS, 0, 0);
	return parts < 0 ? 0 : (int)(parts > 256 ? 256 : parts);
}

void access_status_text(HWND w, wchar_t *out, int room) {
	out[0] = 0;
	int parts = access_status_parts(w);
	remote r;
	if (!parts || !remote_open(w, &r)) {
		return;
	}
	/* NVDA's status bar text: its parts, one after the other. */
	for (int i = 0; i < parts; i++) {
		wchar_t part[ACCESS_TEXT];
		status_text(&r, w, i, part, ACCESS_TEXT);
		size_t at = wcslen(out);
		if (part[0] && at + 2 < (size_t)room) {
			_snwprintf(out + at, (size_t)room - at - 1, L"%ls%ls", at ? L" " : L"", part);
		}
	}
	out[room - 1] = 0;
	remote_close(&r);
}
