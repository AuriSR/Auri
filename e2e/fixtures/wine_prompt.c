/* Dialogs as setup programs have them, for Auri to read under Wine
 * (e2e/harness/scenario_wine_access.sh): the first has no title and no
 * control that takes the focus (a message, a progress bar, a button not
 * available yet), and closes by itself once the bar is full; the second has
 * no title either, its message a link's text (SysLink, as Wine's own
 * installers of Mono and Gecko have it), and a button in focus that asks
 * for more. */
#include <windows.h>
#include <commctrl.h>

enum { ID_BAR = 101, TIMER_FILL = 1, TICKS = 40 };

/* A dialog of no controls, in the memory a template is laid out in. */
typedef struct {
	DLGTEMPLATE head;
	WORD menu, class, title;
} empty_dialog;

static const empty_dialog EMPTY = {{WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_MODALFRAME | DS_CENTER, 0, 0, 0, 0, 220, 90}, 0, 0, 0};

static HWND control(HWND w, const wchar_t *class, const wchar_t *text, DWORD style, int x, int y, int cx, int cy, int id) {
	return CreateWindowExW(0, class, text, WS_CHILD | WS_VISIBLE | style, x, y, cx, cy, w, (HMENU)(INT_PTR)id, GetModuleHandleW(NULL), NULL);
}

static INT_PTR CALLBACK waiting(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	static int ticks;
	(void)wp, (void)lp;
	switch (message) {
	case WM_INITDIALOG:
		control(w, L"Static", L"Preparing the files of the program. This may take a while.", 0, 20, 20, 380, 20, 100);
		control(w, PROGRESS_CLASSW, L"", 0, 20, 50, 380, 20, ID_BAR);
		control(w, L"Button", L"Cancel", WS_DISABLED, 20, 90, 90, 26, 102);
		SetTimer(w, TIMER_FILL, 200, NULL);
		/* No control takes the focus: the dialog has none. */
		SetFocus(NULL);
		return FALSE;
	case WM_TIMER:
		if (++ticks == TICKS) {
			EndDialog(w, 0);
		}
		return TRUE;
	}
	return FALSE;
}

static INT_PTR CALLBACK asking(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	(void)lp;
	switch (message) {
	case WM_INITDIALOG:
		control(w, WC_LINK, L"The program needs a <a href=\"http://192.0.2.1/\">part of its own</a> that is not installed.", 0, 20, 20, 380, 40, 100);
		SetFocus(control(w, L"Button", L"&Install", WS_TABSTOP | BS_DEFPUSHBUTTON, 20, 90, 90, 26, IDOK));
		control(w, L"Button", L"Cancel", WS_TABSTOP, 130, 90, 90, 26, IDCANCEL);
		return FALSE;
	case WM_COMMAND:
		if (LOWORD(wp) == IDOK || LOWORD(wp) == IDCANCEL) {
			EndDialog(w, LOWORD(wp));
		}
		return TRUE;
	}
	return FALSE;
}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE previous, PWSTR line, int show) {
	(void)previous, (void)line, (void)show;
	INITCOMMONCONTROLSEX common = {sizeof(common), ICC_PROGRESS_CLASS | ICC_LINK_CLASS};
	InitCommonControlsEx(&common);
	DialogBoxIndirectParamW(instance, &EMPTY.head, NULL, waiting, 0);
	DialogBoxIndirectParamW(instance, &EMPTY.head, NULL, asking, 0);
	return 0;
}
