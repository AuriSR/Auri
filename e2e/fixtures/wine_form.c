/* A Windows program's form, of Windows' own controls, for Auri to read under
 * Wine (e2e/harness/scenario_wine_access.sh): a labelled field, a check box,
 * a drop-down list, a list and two buttons; Tab moves between them as in a
 * dialog. Escape or Cancel ends it. */
#include <windows.h>

enum { ID_NAME = 100, ID_REMEMBER, ID_SIZE, ID_COLORS, ID_OK = IDOK, ID_CANCEL = IDCANCEL };

static HWND add(HWND parent, const wchar_t *cls, const wchar_t *text, DWORD style, int x, int y, int w, int h, int id) {
	return CreateWindowExW(0, cls, text, WS_CHILD | WS_VISIBLE | style, x, y, w, h, parent, (HMENU)(INT_PTR)id, GetModuleHandleW(NULL), NULL);
}

static LRESULT CALLBACK form(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	switch (message) {
	case WM_CREATE: {
		add(w, L"Static", L"&Name:", 0, 10, 12, 80, 20, -1);
		HWND name = add(w, L"Edit", L"", WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL, 100, 10, 200, 22, ID_NAME);
		add(w, L"Button", L"&Remember me", WS_TABSTOP | BS_AUTOCHECKBOX, 10, 44, 200, 20, ID_REMEMBER);
		add(w, L"Static", L"Size:", 0, 10, 78, 80, 20, -1);
		HWND size = add(w, L"ComboBox", L"", WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 100, 76, 200, 120, ID_SIZE);
		const wchar_t *sizes[] = {L"Small", L"Medium", L"Large"};
		for (int i = 0; i < 3; i++) {
			SendMessageW(size, CB_ADDSTRING, 0, (LPARAM)sizes[i]);
		}
		SendMessageW(size, CB_SETCURSEL, 1, 0);
		add(w, L"Static", L"Colors:", 0, 10, 110, 80, 20, -1);
		HWND colors = add(w, L"ListBox", L"", WS_BORDER | WS_TABSTOP | LBS_NOTIFY, 100, 108, 200, 70, ID_COLORS);
		const wchar_t *names[] = {L"Red", L"Green", L"Blue"};
		for (int i = 0; i < 3; i++) {
			SendMessageW(colors, LB_ADDSTRING, 0, (LPARAM)names[i]);
		}
		SendMessageW(colors, LB_SETCURSEL, 0, 0);
		add(w, L"Button", L"OK", WS_TABSTOP | BS_DEFPUSHBUTTON, 100, 190, 90, 26, ID_OK);
		add(w, L"Button", L"Cancel", WS_TABSTOP | BS_PUSHBUTTON, 210, 190, 90, 26, ID_CANCEL);
		SetFocus(name);
		return 0;
	}
	case WM_COMMAND:
		if (LOWORD(wp) == ID_CANCEL) {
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
	c.lpfnWndProc = form;
	c.hInstance = instance;
	c.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
	c.hbrBackground = (HBRUSH)(COLOR_BTNFACE + 1);
	c.lpszClassName = L"AuriWineForm";
	RegisterClassW(&c);
	HWND w = CreateWindowExW(WS_EX_CONTROLPARENT, L"AuriWineForm", L"Auri Wine Form", WS_OVERLAPPEDWINDOW, 100, 100, 340, 270, NULL, NULL, instance, NULL);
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
