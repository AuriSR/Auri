/* Windows' common controls, for Auri to read under Wine
 * (e2e/harness/scenario_wine_access.sh): a list view of files with two
 * columns, a tree of folders, tabs, a slider, and a button that opens a
 * message box (a dialog, #32770). Tab moves between them as in a dialog;
 * Escape outside the message box ends it. */
#include <windows.h>
#include <commctrl.h>

enum { ID_FILES = 100, ID_FOLDERS, ID_TABS, ID_VOLUME, ID_ABOUT };

/* What had the focus when the window was left: given it again when the window comes back, as programs do. */
static HWND g_focus;

static HWND add(HWND parent, const wchar_t *cls, const wchar_t *text, DWORD style, int y, int h, int id) {
	return CreateWindowExW(0, cls, text, WS_CHILD | WS_VISIBLE | style, 100, y, 260, h, parent, (HMENU)(INT_PTR)id, GetModuleHandleW(NULL), NULL);
}

static void label(HWND parent, const wchar_t *text, int y) {
	CreateWindowExW(0, L"Static", text, WS_CHILD | WS_VISIBLE, 10, y + 2, 85, 20, parent, NULL, GetModuleHandleW(NULL), NULL);
}

static void files(HWND list) {
	const wchar_t *columns[] = {L"Name", L"Size"};
	for (int i = 0; i < 2; i++) {
		LVCOLUMNW c = {LVCF_TEXT | LVCF_WIDTH, 0, i ? 80 : 150, (wchar_t *)columns[i], 0, 0, 0, 0, 0, 0, 0};
		SendMessageW(list, LVM_INSERTCOLUMNW, (WPARAM)i, (LPARAM)&c);
	}
	const wchar_t *rows[][2] = {{L"readme.txt", L"2 KB"}, {L"notes.txt", L"5 KB"}, {L"todo.txt", L"1 KB"}};
	for (int i = 0; i < 3; i++) {
		LVITEMW item = {0};
		item.mask = LVIF_TEXT;
		item.iItem = i;
		item.pszText = (wchar_t *)rows[i][0];
		SendMessageW(list, LVM_INSERTITEMW, 0, (LPARAM)&item);
		item.iSubItem = 1;
		item.pszText = (wchar_t *)rows[i][1];
		SendMessageW(list, LVM_SETITEMTEXTW, (WPARAM)i, (LPARAM)&item);
	}
	LVITEMW first = {0};
	first.stateMask = first.state = LVIS_FOCUSED | LVIS_SELECTED;
	SendMessageW(list, LVM_SETITEMSTATE, 0, (LPARAM)&first);
}

static HTREEITEM folder(HWND tree, HTREEITEM parent, const wchar_t *name) {
	TVINSERTSTRUCTW in = {0};
	in.hParent = parent;
	in.hInsertAfter = TVI_LAST;
	in.item.mask = TVIF_TEXT;
	in.item.pszText = (wchar_t *)name;
	return (HTREEITEM)SendMessageW(tree, TVM_INSERTITEMW, 0, (LPARAM)&in);
}

static LRESULT CALLBACK window(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	switch (message) {
	case WM_CREATE: {
		label(w, L"&Files:", 10);
		HWND list = add(w, WC_LISTVIEWW, L"", WS_BORDER | WS_TABSTOP | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS, 10, 80, ID_FILES);
		files(list);
		label(w, L"F&olders:", 100);
		HWND tree = add(w, WC_TREEVIEWW, L"", WS_BORDER | WS_TABSTOP | TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT | TVS_SHOWSELALWAYS, 100, 80, ID_FOLDERS);
		HTREEITEM documents = folder(tree, TVI_ROOT, L"Documents");
		folder(tree, documents, L"Letters");
		folder(tree, documents, L"Reports");
		folder(tree, TVI_ROOT, L"Music");
		SendMessageW(tree, TVM_SELECTITEM, TVGN_CARET, (LPARAM)documents);
		HWND tabs = add(w, WC_TABCONTROLW, L"", WS_TABSTOP, 190, 26, ID_TABS);
		const wchar_t *names[] = {L"General", L"Sound", L"Display"};
		for (int i = 0; i < 3; i++) {
			TCITEMW tab = {TCIF_TEXT, 0, 0, (wchar_t *)names[i], 0, -1, 0};
			SendMessageW(tabs, TCM_INSERTITEMW, (WPARAM)i, (LPARAM)&tab);
		}
		label(w, L"&Volume:", 226);
		HWND volume = add(w, TRACKBAR_CLASSW, L"", WS_TABSTOP | TBS_HORZ, 226, 30, ID_VOLUME);
		SendMessageW(volume, TBM_SETRANGE, TRUE, MAKELPARAM(0, 100));
		SendMessageW(volume, TBM_SETPOS, TRUE, 50);
		add(w, L"Button", L"&About...", WS_TABSTOP | BS_PUSHBUTTON, 266, 26, ID_ABOUT);
		SetFocus(list);
		return 0;
	}
	case WM_ACTIVATE:
		if (LOWORD(wp) == WA_INACTIVE) {
			g_focus = GetFocus();
		} else if (g_focus) {
			SetFocus(g_focus);
			return 0;
		}
		break;
	case WM_COMMAND:
		if (LOWORD(wp) == ID_ABOUT) {
			MessageBoxW(w, L"Auri test controls, version 1.", L"About", MB_OK | MB_ICONINFORMATION);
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
	INITCOMMONCONTROLSEX common = {sizeof(common), ICC_LISTVIEW_CLASSES | ICC_TREEVIEW_CLASSES | ICC_TAB_CLASSES | ICC_BAR_CLASSES};
	InitCommonControlsEx(&common);
	WNDCLASSW c = {0};
	c.lpfnWndProc = window;
	c.hInstance = instance;
	c.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
	c.hbrBackground = (HBRUSH)(COLOR_BTNFACE + 1);
	c.lpszClassName = L"AuriWineControls";
	RegisterClassW(&c);
	HWND w = CreateWindowExW(WS_EX_CONTROLPARENT, L"AuriWineControls", L"Auri Wine Controls", WS_OVERLAPPEDWINDOW, 100, 100, 400, 340, NULL, NULL, instance, NULL);
	ShowWindow(w, show);
	MSG m;
	while (GetMessageW(&m, NULL, 0, 0) > 0) {
		/* Tab, the arrows and Escape as in a dialog. */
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
