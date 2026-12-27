/* A program that is a dialog made from a template (e2e/fixtures/wine_dialog.rc),
 * for Auri to read under Wine (e2e/harness/scenario_wine_access.sh): its
 * message, a group box, radio buttons, a check box, a field, and a progress
 * bar the Copy button fills by a quarter every tenth of a second. OK, Cancel
 * and Escape end it. */
#include <windows.h>
#include <commctrl.h>

enum { ID_DIALOG = 100, ID_SPEAKERS, ID_HEADPHONES, ID_MUTE, ID_NAME, ID_PROGRESS, ID_COPY, TIMER_COPY = 1 };

static INT_PTR CALLBACK dialog(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	(void)lp;
	switch (message) {
	case WM_INITDIALOG:
		CheckRadioButton(w, ID_SPEAKERS, ID_HEADPHONES, ID_SPEAKERS);
		return TRUE;
	case WM_COMMAND:
		if (LOWORD(wp) == ID_COPY) {
			SendDlgItemMessageW(w, ID_PROGRESS, PBM_SETPOS, 0, 0);
			SetTimer(w, TIMER_COPY, 100, NULL);
		} else if (LOWORD(wp) == IDOK || LOWORD(wp) == IDCANCEL) {
			EndDialog(w, LOWORD(wp));
		}
		return TRUE;
	case WM_TIMER:
		if (SendDlgItemMessageW(w, ID_PROGRESS, PBM_DELTAPOS, 25, 0) + 25 >= 100) {
			KillTimer(w, TIMER_COPY);
		}
		return TRUE;
	}
	return FALSE;
}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE previous, PWSTR line, int show) {
	(void)previous, (void)line, (void)show;
	INITCOMMONCONTROLSEX common = {sizeof(common), ICC_PROGRESS_CLASS};
	InitCommonControlsEx(&common);
	return (int)DialogBoxParamW(instance, MAKEINTRESOURCEW(ID_DIALOG), NULL, dialog, 0);
}
