/*
 * auri-wine-host: Auri's stand-in for NVDA inside a Wine prefix.
 *
 * Programs written for NVDA speak through the client library NVDA gives
 * them (nvdaControllerClient.dll, which they bring along, often under
 * Tolk), which calls NVDA over ncalrpc at `NvdaCtlr.<session>.<desktop>`.
 * This host serves that endpoint with NVDA's interfaces and passes what is
 * asked on to Auri (link.c). While Auri is there it also is what libraries
 * look for to find NVDA: a hidden window of class `wxWindowClassNR` named
 * "NVDA", and the system's screen reader flag (SPI_SETSCREENREADER), so
 * that Tolk and the like choose it rather than SAPI.
 *
 * One host runs per Wine session and desktop (host_desktops.c); it is a
 * system process of Wine's, which does not keep the prefix running, and
 * ends when the prefix shuts down.
 *
 * usage: auri-wine-host.exe [--info <path of Auri's wine.json>] [--on-station] [--desktop]
 *        auri-wine-host32.exe --hooks <process of the host of 64 bits>  (access_hooks.c)
 */
#include "link.h"
#include "access.h"
#include "host.h"
#include "nvda_controller.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <tlhelp32.h>

/* Wine's process information class that makes a process a system process
 * (Wine's include/winternl.h): Wine returns an event set when the prefix
 * shuts down. Windows refuses the class. */
#define WINE_MAKE_PROCESS_SYSTEM 1000u
/* How often the link is tried, or Auri asked whether it is still there, and
 * whether a program of the user's still runs. */
#define CHECK_MS 1000
/* How often a program of the user's is looked for where none runs yet and the prefix is up already: a game Proton
 * starts looks for a screen reader as it starts. */
#define LOOK_MS 50
/* A host of a desktop other than Default ends when the windows of the user's programs there have been
 * gone this long, or no program of the user's runs this long after it started. */
#define LEAVE_MS 5000
#define START_GRACE_MS 10000
/* How long a desktop's host waits for a window of the user's on it at all, and how long calls in progress have to
 * be answered as the host leaves. */
#define UNSEEN_MS 30000
#define LEAVE_CALLS_MS 2000

typedef LONG(WINAPI *set_information_process)(HANDLE, ULONG, PVOID, ULONG);

void __RPC_FAR *__RPC_USER midl_user_allocate(size_t size) {
	return malloc(size);
}

void __RPC_USER midl_user_free(void *p) {
	free(p);
}

static error_status_t gone(void) {
	return HOST_GONE;
}

error_status_t __stdcall auri_testIfRunning(void) {
	return link_is_up() || link_connect() ? 0 : gone();
}

error_status_t __stdcall auri_speakText(const wchar_t *text) {
	return link_send_text('S', text, NULL, 0, NULL, 0, NULL) ? 0 : gone();
}

error_status_t __stdcall auri_cancelSpeech(void) {
	return link_send('C', NULL, 0, NULL, 0, NULL) ? 0 : gone();
}

error_status_t __stdcall auri_brailleMessage(const wchar_t *message) {
	return link_send_text('B', message, NULL, 0, NULL, 0, NULL) ? 0 : gone();
}

error_status_t __stdcall auri_getProcessId(unsigned long *pid) {
	if (!link_is_up()) {
		return gone();
	}
	/* A process of this prefix that a program can open: this one. */
	*pid = GetCurrentProcessId();
	return 0;
}

/* NVDA's symbol level as one byte to Auri: none 0, some 1, most 2, all 3, character 4, the
 * user's 255. False for a level NVDA does not have. */
static int symbol_level_byte(int level, char *byte) {
	switch (level) {
	case SYMBOL_LEVEL_NONE: *byte = 0; return 1;
	case SYMBOL_LEVEL_SOME: *byte = 1; return 1;
	case SYMBOL_LEVEL_MOST: *byte = 2; return 1;
	case SYMBOL_LEVEL_ALL: *byte = 3; return 1;
	case SYMBOL_LEVEL_CHAR: *byte = 4; return 1;
	case SYMBOL_LEVEL_UNCHANGED: *byte = (char)255; return 1;
	default: return 0;
	}
}

int host_ssml_head(int symbol_level, int priority, int asynchronous, char head[3]) {
	if (!symbol_level_byte(symbol_level, &head[2]) || (priority != SPEECH_PRIORITY_NORMAL && priority != SPEECH_PRIORITY_NEXT && priority != SPEECH_PRIORITY_NOW)) {
		return 0;
	}
	head[0] = asynchronous ? 1 : 0;
	head[1] = (char)priority;
	return 1;
}

error_status_t __stdcall auri_speakSsml(const wchar_t *ssml, const SYMBOL_LEVEL symbolLevel, const SPEECH_PRIORITY priority, const boolean asynchronous) {
	char head[3];
	if (!host_ssml_head(symbolLevel, priority, asynchronous, head)) {
		return ERROR_INVALID_PARAMETER;
	}
	if (asynchronous) {
		return link_send_text('Y', ssml, head, 3, NULL, 0, NULL) ? 0 : gone();
	}
	/* Waited for on a connection of its own: the program's other calls (cancelSpeech among
	 * them, as NVDA serves them meanwhile) go on over the link they share. */
	char answer[4] = {0};
	unsigned answered = 0;
	SOCKET alone = link_open(SPOKEN_WAIT_MS);
	if (alone == INVALID_SOCKET) {
		return gone();
	}
	host_wait_begins(alone);
	int ok = link_exchange_text(alone, 'Y', ssml, head, 3, answer, sizeof(answer), &answered);
	host_wait_ends(alone);
	closesocket(alone);
	if (!ok) {
		return gone();
	}
	/* What NVDA answers a wait that a cancel ended. */
	return answered >= 1 && answer[0] ? ERROR_CANCELLED : 0;
}

error_status_t __stdcall auri_onSsmlMarkReached(const wchar_t *mark) {
	(void)mark;
	return ERROR_CALL_NOT_IMPLEMENTED;
}

error_status_t __stdcall auri_isSpeaking(boolean *speaking) {
	char answer[1] = {0};
	unsigned answered = 0;
	if (!link_send('Q', NULL, 0, answer, sizeof(answer), &answered) || answered != 1) {
		return gone();
	}
	*speaking = answer[0] != 0;
	return 0;
}

/* NVDA's endpoint for this session and desktop (its generateDesktopSpecificNamespace).
 * Read on a thread of its own: see show_presence. */
static DWORD WINAPI endpoint_thread(void *name) {
	DWORD session = 0;
	ProcessIdToSessionId(GetCurrentProcessId(), &session);
	wchar_t desktop[64] = L"Default";
	GetUserObjectInformationW(GetThreadDesktop(GetCurrentThreadId()), UOI_NAME, desktop, sizeof(desktop), NULL);
	_snwprintf((wchar_t *)name, 128, L"NvdaCtlr.%lu.%ls", (unsigned long)session, desktop);
	((wchar_t *)name)[127] = 0;
	return 0;
}

static void endpoint(wchar_t name[128]) {
	wcscpy(name, L"NvdaCtlr.1.Default");
	HANDLE thread = CreateThread(NULL, 0, endpoint_thread, name, 0, NULL);
	if (thread) {
		WaitForSingleObject(thread, INFINITE);
		CloseHandle(thread);
	}
}

static int serve(void) {
	wchar_t name[128];
	endpoint(name);
	RPC_STATUS status = RpcServerUseProtseqEpW((RPC_WSTR)L"ncalrpc", RPC_C_PROTSEQ_MAX_REQS_DEFAULT, (RPC_WSTR)name, NULL);
	if (status != RPC_S_OK) {
		/* RPC_S_DUPLICATE_ENDPOINT: another serves it here (NVDA itself, under Wine). */
		fprintf(stderr, "auri-wine-host: endpoint %ls not taken (%ld)\n", name, (long)status);
		return 0;
	}
	RPC_IF_HANDLE interfaces[] = {
		auri_NvdaController_v1_0_s_ifspec, auri_NvdaController2_v1_0_s_ifspec, auri_NvdaController3_v1_0_s_ifspec, auri_AuriMarks_v1_0_s_ifspec,
	};
	for (size_t i = 0; i < ARRAYSIZE(interfaces); i++) {
		status = RpcServerRegisterIf2(interfaces[i], NULL, NULL, RPC_IF_ALLOW_CALLBACKS_WITH_NO_AUTH, RPC_C_LISTEN_MAX_CALLS_DEFAULT, (unsigned)-1, NULL);
		if (status != RPC_S_OK) {
			fprintf(stderr, "auri-wine-host: interface %u not registered (%ld)\n", (unsigned)i, (long)status);
			return 0;
		}
	}
	status = RpcServerListen(1, RPC_C_LISTEN_MAX_CALLS_DEFAULT, TRUE);
	return status == RPC_S_OK || status == RPC_S_ALREADY_LISTENING;
}

static LRESULT CALLBACK window_procedure(HWND window, UINT message, WPARAM w, LPARAM l) {
	return DefWindowProcW(window, message, w, l);
}

/* What libraries look for to find NVDA, shown by a thread of its own until
 * `stop` is set: its window, and the screen reader flag (set only if it was
 * off, and put back). A thread with a window holds the desktop, and while
 * the desktop is held Wine's desktop process stays and the prefix never shuts
 * down: the thread ends when it is not needed, and the host's main thread
 * never touches the desktop. */
static volatile LONG g_close_desktop;

static DWORD WINAPI presence_thread(void *stop) {
	WNDCLASSW class = {0};
	class.lpfnWndProc = window_procedure;
	class.hInstance = GetModuleHandleW(NULL);
	class.lpszClassName = L"wxWindowClassNR";
	RegisterClassW(&class);
	HWND window = CreateWindowExW(0, L"wxWindowClassNR", L"NVDA", WS_POPUP, 0, 0, 0, 0, NULL, NULL, GetModuleHandleW(NULL), NULL);
	if (window) {
		SetPropW(window, HOST_TELLS_MARKS, (HANDLE)1);
	}
	BOOL on = FALSE, set = FALSE;
	if (SystemParametersInfoW(SPI_GETSCREENREADER, 0, &on, 0) && !on) {
		set = SystemParametersInfoW(SPI_SETSCREENREADER, TRUE, NULL, SPIF_SENDCHANGE);
	}
	while (MsgWaitForMultipleObjects(1, (HANDLE *)&stop, FALSE, INFINITE, QS_ALLINPUT) != WAIT_OBJECT_0) {
		MSG message;
		while (PeekMessageW(&message, NULL, 0, 0, PM_REMOVE)) {
			TranslateMessage(&message);
			DispatchMessageW(&message);
		}
	}
	if (window) {
		RemovePropW(window, HOST_TELLS_MARKS);
		DestroyWindow(window);
	}
	if (set) {
		SystemParametersInfoW(SPI_SETSCREENREADER, FALSE, NULL, SPIF_SENDCHANGE);
	}
	/* The window brought Wine's desktop process up, and nothing else may use
	 * the desktop: Wine closes it as its last user leaves, and a system
	 * process is not a user. Closed as Wine closes it, the prefix shuts down. */
	if (InterlockedCompareExchange(&g_close_desktop, 0, 0)) {
		PostMessageW(GetDesktopWindow(), WM_CLOSE, 0, 0);
	}
	return 0;
}

static HANDLE g_presence, g_presence_stop;

/* Shown or not; taken away because no program of the user's runs any more, `alone`. */
static void show_presence(int shown, int alone) {
	/* Programs are read for Auri while they may be shown to it: the reading thread too holds the desktop. */
	if (shown) {
		access_start();
	} else {
		access_stop();
	}
	if (shown && !g_presence) {
		g_presence_stop = CreateEventW(NULL, TRUE, FALSE, NULL);
		g_presence = g_presence_stop ? CreateThread(NULL, 0, presence_thread, g_presence_stop, 0, NULL) : NULL;
		if (!g_presence && g_presence_stop) {
			CloseHandle(g_presence_stop);
			g_presence_stop = NULL;
		}
	} else if (!shown && g_presence) {
		InterlockedExchange(&g_close_desktop, alone);
		SetEvent(g_presence_stop);
		WaitForSingleObject(g_presence, 5000);
		CloseHandle(g_presence);
		CloseHandle(g_presence_stop);
		g_presence = g_presence_stop = NULL;
	}
}

/* Wine's own programs, in every prefix, and this host: not the user's. */
static const wchar_t *const WINE_OWN[] = {
	L"services.exe", L"winedevice.exe", L"plugplay.exe", L"svchost.exe", L"rpcss.exe", L"explorer.exe",
	L"conhost.exe", L"wineboot.exe", L"winemenubuilder.exe", L"auri-wine-host64.exe", L"auri-wine-host32.exe",
};

/* What runs beside a game in a prefix of Proton's, before it and after it: Proton's stand-in for Steam starts the
 * game and stays until the prefix shuts down. (In another prefix these are programs of the user's, or start one:
 * Steam itself, a page of the control panel, start.exe.) */
static const wchar_t *const PROTON_OWN[] = {
	L"start.exe", L"steam.exe", L"steamservice.exe", L"steamwebhelper.exe", L"rundll32.exe", L"winedbg.exe",
};

/* Whether the prefix is one of Proton's: Steam says so to what it runs, and keeps it in a directory of its own. */
static int is_protons(void) {
	static int known = -1;
	if (known < 0) {
		char prefix[3 * 1024] = {0};
		unsigned length = link_prefix(prefix, sizeof(prefix) - 1);
		prefix[length < sizeof(prefix) ? length : sizeof(prefix) - 1] = 0;
		known = GetEnvironmentVariableW(L"STEAM_COMPAT_DATA_PATH", NULL, 0) > 0 || strstr(prefix, "/compatdata/") != NULL;
	}
	return known;
}

static int among(const wchar_t *exe, const wchar_t *const *names, size_t count) {
	for (size_t i = 0; i < count; i++) {
		if (!_wcsicmp(exe, names[i])) {
			return 1;
		}
	}
	return 0;
}

int host_is_wine_own(const wchar_t *exe) {
	return among(exe, WINE_OWN, ARRAYSIZE(WINE_OWN)) || (is_protons() && among(exe, PROTON_OWN, ARRAYSIZE(PROTON_OWN)));
}

/* Whether a program of the user's runs in the prefix: one that may look for NVDA. */
static int users_program_runs(void) {
	HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
	if (snapshot == INVALID_HANDLE_VALUE) {
		return 1;
	}
	PROCESSENTRY32W entry = {0};
	entry.dwSize = sizeof(entry);
	int found = 0;
	for (BOOL more = Process32FirstW(snapshot, &entry); more && !found; more = Process32NextW(snapshot, &entry)) {
		found = entry.th32ProcessID != 0 && !host_is_wine_own(entry.szExeFile);
	}
	CloseHandle(snapshot);
	return found;
}

/* Started on a window station other than the user's (by a service), the host sees no program's window:
 * it starts again on the user's, WinSta0\Default, and ends. */
static int on_users_station(void) {
	wchar_t name[64] = L"";
	return GetUserObjectInformationW(GetProcessWindowStation(), UOI_NAME, name, sizeof(name), NULL) && !_wcsicmp(name, L"WinSta0");
}

static int started_on_users_station(void) {
	static wchar_t desktop[] = L"WinSta0\\Default";
	static wchar_t line[4096];
	STARTUPINFOW start = {sizeof(start)};
	PROCESS_INFORMATION started;
	start.lpDesktop = desktop;
	if (_snwprintf(line, ARRAYSIZE(line) - 1, L"%ls --on-station", GetCommandLineW()) < 0 ||
		!CreateProcessW(NULL, line, NULL, NULL, FALSE, 0, NULL, NULL, &start, &started)) {
		return 0;
	}
	CloseHandle(started.hThread);
	CloseHandle(started.hProcess);
	return 1;
}

/* Wait until the next check of the link: true when the prefix shuts down. With `looking`, no longer than until a
 * program of the user's runs. */
static int waited_for_shutdown(HANDLE shutdown, int looking) {
	DWORD step = looking ? LOOK_MS : CHECK_MS;
	for (DWORD waited = 0; waited < CHECK_MS; waited += step) {
		if (shutdown ? WaitForSingleObject(shutdown, step) == WAIT_OBJECT_0 : (Sleep(step), 0)) {
			return 1;
		}
		if (looking && users_program_runs()) {
			break;
		}
	}
	return 0;
}

static HANDLE become_system_process(void) {
	set_information_process set = (set_information_process)(void (*)(void))GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "NtSetInformationProcess");
	HANDLE shutdown = NULL;
	if (!set || set(GetCurrentProcess(), WINE_MAKE_PROCESS_SYSTEM, &shutdown, sizeof(shutdown)) != 0) {
		return NULL;
	}
	return shutdown;
}

/* A program with windows, not a console one: started with the prefix,
 * Wine would give a console program a console window of its own. */
int WINAPI wWinMain(HINSTANCE instance, HINSTANCE previous, PWSTR line, int show) {
	(void)instance, (void)previous, (void)line, (void)show;
	const wchar_t *info = NULL;
	int restarted = 0, of_desktop = 0;
	for (int i = 1; i < __argc; i++) {
		if (!wcscmp(__wargv[i], L"--info") && i + 1 < __argc) {
			info = __wargv[++i];
		} else if (!wcscmp(__wargv[i], L"--on-station")) {
			restarted = 1;
		} else if (!wcscmp(__wargv[i], L"--desktop")) {
			of_desktop = 1;
		}
	}
	/* First: a system process of Wine's does not keep the prefix running. */
	HANDLE shutdown = become_system_process();
	/* The helper of a host of 64 bits, that hooks the programs of 32 for it. */
	access_hooks_shutdown_event(shutdown);
	if (__argc == 3 && !wcscmp(__wargv[1], L"--hooks")) {
		return access_hooks_helper((DWORD)wcstoul(__wargv[2], NULL, 10));
	}
	if (!restarted && !on_users_station() && started_on_users_station()) {
		return 0;
	}
	wchar_t desktop[64], one_name[96];
	host_desktop(desktop);
	host_one_name(desktop, one_name);
	HANDLE one = CreateMutexW(NULL, TRUE, one_name);
	if (!one || GetLastError() == ERROR_ALREADY_EXISTS) {
		return 0;
	}
	link_start(info);
	/* Linked before the endpoint opens: a program that speaks as soon as it finds it is heard. */
	link_connect();
	if (!serve()) {
		return 1;
	}
	DWORD started = GetTickCount(), last_window = 0;
	for (;;) {
		int up = link_is_up() ? link_check() : link_connect();
		if (of_desktop) {
			/* A desktop's host: there until the windows of the user's programs on it have gone, and it never
			 * closes the desktop (Wine does, once its programs have left). */
			int here = host_users_window_here(), users = users_program_runs();
			DWORD now = GetTickCount();
			last_window = here ? now : last_window;
			int never_here = !here && !last_window && now - started >= UNSEEN_MS;
			if ((!here && last_window && now - last_window >= LEAVE_MS) || never_here || (!users && now - started >= START_GRACE_MS)) {
				break;
			}
			show_presence(up && users, 0);
		} else {
			int users = users_program_runs();
			show_presence(up && users, !users);
			if (up) {
				host_serve_desktops();
			}
		}
		if (waited_for_shutdown(shutdown, !of_desktop && is_protons() && !users_program_runs())) {
			break;
		}
	}
	show_presence(0, 0);
	/* No program finds the host now; those whose calls wait have them answered before it stops serving. */
	host_end_waits(LEAVE_CALLS_MS);
	RpcMgmtStopServerListening(NULL);
	return 0;
}
