/* A Windows program with a menu bar, for Auri to read under Wine
 * (e2e/harness/scenario_wine_access.sh): File with accelerators, a
 * separator and a submenu, View with a checked item, one that is not
 * available and a submenu of a hundred items (more than a menu was once
 * told with); a field has the focus. Escape outside the menus ends it. */
#include <windows.h>

enum { ID_TEXT = 100, ID_NEW, ID_OPEN, ID_ONE, ID_TWO, ID_EXIT, ID_WRAP, ID_STATUS, ID_LONG = 200 };

static HMENU menus(void) {
	HMENU recent = CreatePopupMenu();
	AppendMenuW(recent, MF_STRING, ID_ONE, L"&one.txt");
	AppendMenuW(recent, MF_STRING, ID_TWO, L"&two.txt");
	HMENU file = CreatePopupMenu();
	AppendMenuW(file, MF_STRING, ID_NEW, L"&New\tCtrl+N");
	AppendMenuW(file, MF_STRING, ID_OPEN, L"&Open...\tCtrl+O");
	AppendMenuW(file, MF_POPUP, (UINT_PTR)recent, L"&Recent");
	AppendMenuW(file, MF_SEPARATOR, 0, NULL);
	AppendMenuW(file, MF_STRING, ID_EXIT, L"E&xit");
	HMENU view = CreatePopupMenu();
	AppendMenuW(view, MF_STRING | MF_CHECKED, ID_WRAP, L"&Word wrap");
	AppendMenuW(view, MF_STRING | MF_GRAYED, ID_STATUS, L"&Status bar");
	HMENU longer = CreatePopupMenu();
	for (int i = 1; i <= 100; i++) {
		wchar_t name[16];
		wsprintfW(name, L"Item %d", i);
		AppendMenuW(longer, MF_STRING, ID_LONG + i, name);
	}
	AppendMenuW(view, MF_POPUP, (UINT_PTR)longer, L"&Long");
	HMENU bar = CreateMenu();
	AppendMenuW(bar, MF_POPUP, (UINT_PTR)file, L"&File");
	AppendMenuW(bar, MF_POPUP, (UINT_PTR)view, L"&View");
	return bar;
}

static LRESULT CALLBACK window(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	switch (message) {
	case WM_CREATE: {
		CreateWindowExW(0, L"Static", L"&Text:", WS_CHILD | WS_VISIBLE, 10, 12, 60, 20, w, (HMENU)(INT_PTR)-1, GetModuleHandleW(NULL), NULL);
		HWND text = CreateWindowExW(0, L"Edit", L"", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL, 80, 10, 200, 22, w,
			(HMENU)(INT_PTR)ID_TEXT, GetModuleHandleW(NULL), NULL);
		SetFocus(text);
		return 0;
	}
	case WM_COMMAND:
		if (LOWORD(wp) == ID_EXIT) {
			DestroyWindow(w);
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
	WNDCLASSW c = {0};
	c.lpfnWndProc = window;
	c.hInstance = instance;
	c.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
	c.hbrBackground = (HBRUSH)(COLOR_BTNFACE + 1);
	c.lpszClassName = L"AuriWineMenu";
	RegisterClassW(&c);
	HWND w = CreateWindowExW(0, L"AuriWineMenu", L"Auri Wine Menu", WS_OVERLAPPEDWINDOW, 100, 100, 320, 160, NULL, menus(), instance, NULL);
	ShowWindow(w, show);
	MSG m;
	while (GetMessageW(&m, NULL, 0, 0) > 0) {
		if (m.message == WM_KEYDOWN && m.wParam == VK_ESCAPE) {
			DestroyWindow(w);
			continue;
		}
		TranslateMessage(&m);
		DispatchMessageW(&m);
	}
	return 0;
}
