/* Controls whose kind or facts take more than their class, for Auri to read
 * under Wine (e2e/harness/scenario_wine_access.sh): a field made a password
 * by the character it shows, a drop-down list that draws its own items, a
 * tree with check boxes, a panel of its own class that tells the focus on
 * itself while a field inside it has it (as MFC's do), a rich edit control
 * of two paragraphs (its first word bold), an etched line, and a status bar of two parts. F2 shows
 * a balloon (a notification); Escape ends it. */
#include <windows.h>
#include <commctrl.h>
#include <richedit.h>

enum { ID_PIN = 100, ID_COLOR, ID_PARTS, ID_GO, ID_INSIDE, ID_NOTES, ID_STATUS };

static const wchar_t *const colors[] = {L"Red", L"Green", L"Blue"};
static HWND g_panel, g_inside, g_balloon;

static HWND add(HWND parent, const wchar_t *cls, const wchar_t *text, DWORD style, int x, int y, int w, int h, int id) {
	return CreateWindowExW(0, cls, text, WS_CHILD | WS_VISIBLE | style, x, y, w, h, parent, (HMENU)(INT_PTR)id, GetModuleHandleW(NULL), NULL);
}

static HTREEITEM part(HWND tree, const wchar_t *text, int checked) {
	TVINSERTSTRUCTW insert = {0};
	insert.hParent = TVI_ROOT, insert.hInsertAfter = TVI_LAST;
	insert.item.mask = TVIF_TEXT;
	insert.item.pszText = (wchar_t *)text;
	HTREEITEM item = (HTREEITEM)SendMessageW(tree, TVM_INSERTITEMW, 0, (LPARAM)&insert);
	TVITEMW state = {0};
	state.mask = TVIF_STATE, state.hItem = item, state.stateMask = TVIS_STATEIMAGEMASK, state.state = INDEXTOSTATEIMAGEMASK(checked ? 2 : 1);
	SendMessageW(tree, TVM_SETITEMW, 0, (LPARAM)&state);
	return item;
}

/* A balloon of the window's, shown where it is tracked to, as a program tells something that happened. */
static void show_balloon(HWND w) {
	TTTOOLINFOW tool = {sizeof(tool)};
	tool.uFlags = TTF_TRACK | TTF_ABSOLUTE | TTF_IDISHWND;
	tool.hwnd = w, tool.uId = (UINT_PTR)w, tool.lpszText = L"Saved to disk";
	if (!g_balloon) {
		g_balloon = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, NULL, WS_POPUP | TTS_BALLOON | TTS_NOPREFIX | TTS_ALWAYSTIP, CW_USEDEFAULT,
			CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, w, NULL, GetModuleHandleW(NULL), NULL);
		SendMessageW(g_balloon, TTM_ADDTOOLW, 0, (LPARAM)&tool);
	}
	SendMessageW(g_balloon, TTM_TRACKPOSITION, 0, MAKELPARAM(260, 160));
	SendMessageW(g_balloon, TTM_TRACKACTIVATE, TRUE, (LPARAM)&tool);
}

static LRESULT CALLBACK panel(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	return DefWindowProcW(w, message, wp, lp);
}

static LRESULT CALLBACK form(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	switch (message) {
	case WM_CREATE: {
		add(w, L"Static", L"&PIN:", 0, 10, 12, 80, 20, -1);
		HWND pin = add(w, L"Edit", L"", WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL, 100, 10, 200, 22, ID_PIN);
		SendMessageW(pin, EM_SETPASSWORDCHAR, L'*', 0);
		add(w, L"Static", L"&Color:", 0, 10, 44, 80, 20, -1);
		HWND color = add(w, L"ComboBox", L"", WS_TABSTOP | CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | WS_VSCROLL, 100, 42, 200, 120, ID_COLOR);
		for (int i = 0; i < 3; i++) {
			SendMessageW(color, CB_ADDSTRING, 0, i);
		}
		SendMessageW(color, CB_SETCURSEL, 1, 0);
		add(w, L"Static", L"Pa&rts:", 0, 10, 76, 80, 20, -1);
		/* Check boxes are set after the tree is made and before it has items, as Windows asks. */
		HWND parts = add(w, WC_TREEVIEWW, L"", WS_BORDER | WS_TABSTOP, 100, 74, 200, 60, ID_PARTS);
		SetWindowLongW(parts, GWL_STYLE, GetWindowLongW(parts, GWL_STYLE) | TVS_CHECKBOXES);
		part(parts, L"Engine", 1);
		part(parts, L"Wheels", 0);
		SendMessageW(parts, TVM_SELECTITEM, TVGN_CARET, (LPARAM)SendMessageW(parts, TVM_GETNEXTITEM, TVGN_ROOT, 0));
		add(w, L"Button", L"&Go inside", WS_TABSTOP | BS_PUSHBUTTON, 100, 142, 120, 24, ID_GO);
		g_panel = CreateWindowExW(WS_EX_CONTROLPARENT, L"AuriPanel", L"", WS_CHILD | WS_VISIBLE, 10, 172, 300, 30, w, NULL, GetModuleHandleW(NULL), NULL);
		add(g_panel, L"Static", L"Inside:", 0, 0, 4, 80, 20, -1);
		g_inside = add(g_panel, L"Edit", L"", WS_BORDER | ES_AUTOHSCROLL, 90, 2, 200, 22, ID_INSIDE);
		add(w, L"Static", L"", SS_ETCHEDHORZ, 10, 208, 300, 2, -1);
		add(w, L"Static", L"&Notes:", 0, 10, 218, 80, 20, -1);
		HWND notes = add(w, L"RICHEDIT50W", L"First line\r\nSecond line", WS_BORDER | WS_TABSTOP | ES_MULTILINE, 100, 216, 200, 50, ID_NOTES);
		/* Its first word bold, in a font and size of its own. */
		CHARFORMAT2W bold = {0};
		bold.cbSize = sizeof(bold), bold.dwMask = CFM_BOLD | CFM_FACE | CFM_SIZE, bold.dwEffects = CFE_BOLD, bold.yHeight = 280;
		wcscpy(bold.szFaceName, L"Tahoma");
		SendMessageW(notes, EM_SETSEL, 0, 5);
		SendMessageW(notes, EM_SETCHARFORMAT, SCF_SELECTION, (LPARAM)&bold);
		SendMessageW(notes, EM_SETSEL, 0, 0);
		HWND status = add(w, STATUSCLASSNAMEW, L"", 0, 0, 0, 0, 0, ID_STATUS);
		int rights[] = {150, -1};
		SendMessageW(status, SB_SETPARTS, 2, (LPARAM)rights);
		SendMessageW(status, SB_SETTEXTW, 0, (LPARAM)L"Ready");
		SendMessageW(status, SB_SETTEXTW, 1, (LPARAM)L"Line 1");
		SetFocus(pin);
		return 0;
	}
	case WM_MEASUREITEM:
		((MEASUREITEMSTRUCT *)lp)->itemHeight = 18;
		return TRUE;
	case WM_DRAWITEM: {
		DRAWITEMSTRUCT *d = (DRAWITEMSTRUCT *)lp;
		FillRect(d->hDC, &d->rcItem, (HBRUSH)(COLOR_WINDOW + 1));
		if (d->itemID != (UINT)-1 && d->itemData < 3) {
			DrawTextW(d->hDC, colors[d->itemData], -1, &d->rcItem, DT_SINGLELINE | DT_VCENTER);
		}
		return TRUE;
	}
	case WM_COMMAND:
		/* The field inside the panel takes the focus, and the panel tells it on itself. */
		if (LOWORD(wp) == ID_GO) {
			SetFocus(g_inside);
			NotifyWinEvent(EVENT_OBJECT_FOCUS, g_panel, OBJID_CLIENT, CHILDID_SELF);
		}
		return 0;
	case WM_DESTROY:
		PostQuitMessage(0);
		return 0;
	}
	return DefWindowProcW(w, message, wp, lp);
}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE previous, PWSTR line, int show) {
	(void)previous, (void)line;
	INITCOMMONCONTROLSEX common = {sizeof(common), ICC_TREEVIEW_CLASSES | ICC_BAR_CLASSES};
	InitCommonControlsEx(&common);
	LoadLibraryW(L"msftedit.dll");
	WNDCLASSW c = {0};
	c.lpfnWndProc = panel;
	c.hInstance = instance;
	c.hbrBackground = (HBRUSH)(COLOR_BTNFACE + 1);
	c.lpszClassName = L"AuriPanel";
	RegisterClassW(&c);
	c.lpfnWndProc = form;
	c.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
	c.lpszClassName = L"AuriWineKinds";
	RegisterClassW(&c);
	HWND w = CreateWindowExW(WS_EX_CONTROLPARENT, L"AuriWineKinds", L"Auri Wine Kinds", WS_OVERLAPPEDWINDOW, 100, 100, 340, 330, NULL, NULL, instance, NULL);
	ShowWindow(w, show);
	MSG m;
	while (GetMessageW(&m, NULL, 0, 0) > 0) {
		if (m.message == WM_KEYDOWN && m.wParam == VK_F2) {
			show_balloon(w);
			continue;
		}
		if (m.message == WM_KEYDOWN && m.wParam == VK_ESCAPE) {
			DestroyWindow(w);
			continue;
		}
		if (!IsDialogMessageW(w, &m)) {
			TranslateMessage(&m);
			DispatchMessageW(&m);
		}
	}
	return 0;
}
