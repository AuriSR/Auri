/* The desktops of the user's window station, each served by a host of its
 * own: Wine's virtual desktops (`wine explorer /desktop=name,WxH program`,
 * as games are often run) are desktops beside Default. A program on one
 * calls NVDA at the endpoint of its desktop, and its windows, their events
 * and the foreground are of that desktop only, so a host on Default hears
 * and sees nothing of it. The host on Default starts one on each other
 * desktop; that one ends once no program of the user's has a window there
 * any more, and lets Wine close the desktop (see host.c). */
#include "host.h"

#include <stdio.h>
#include <tlhelp32.h>

/* A desktop is given a host this long after it is first seen; again this long after its host ended,
 * or after it failed. */
#define SETTLE_MS 1000
#define START_AGAIN_MS 30000
#define RETRY_MS 3000
#define MOST_DESKTOPS 16
/* A desktop not found for this long had gone. */
#define GONE_MS 3000

static DWORD WINAPI name_thread(void *name) {
	wcscpy((wchar_t *)name, L"Default");
	GetUserObjectInformationW(GetThreadDesktop(GetCurrentThreadId()), UOI_NAME, name, 64 * sizeof(wchar_t), NULL);
	((wchar_t *)name)[63] = 0;
	return 0;
}

/* Read on a thread of its own, as the host's main thread never touches the desktop (host.c). */
void host_desktop(wchar_t name[64]) {
	wcscpy(name, L"Default");
	HANDLE thread = CreateThread(NULL, 0, name_thread, name, 0, NULL);
	if (thread) {
		WaitForSingleObject(thread, INFINITE);
		CloseHandle(thread);
	}
}

void host_one_name(const wchar_t *desktop, wchar_t out[96]) {
	if (!_wcsicmp(desktop, L"Default")) {
		wcscpy(out, L"Local\\AuriWineHost");
	} else {
		_snwprintf(out, 95, L"Local\\AuriWineHost.%ls", desktop);
		out[95] = 0;
	}
}

typedef struct {
	wchar_t name[64];
	/* When the desktop was first seen (again, after it had gone), last found, when its host was last started (0:
	 * never), and that host. */
	DWORD seen, found, started;
	HANDLE host;
} desktop_seen;

static desktop_seen g_desktops[MOST_DESKTOPS];

static desktop_seen *seen_desktop(const wchar_t *name, DWORD now) {
	desktop_seen *oldest = &g_desktops[0];
	for (int i = 0; i < MOST_DESKTOPS; i++) {
		if (!_wcsicmp(g_desktops[i].name, name)) {
			desktop_seen *d = &g_desktops[i];
			/* Gone and made again (the same program started on it once more): new, as Wine makes it. */
			if (now - d->found > GONE_MS) {
				d->seen = now, d->started = 0;
			}
			d->found = now;
			return d;
		}
		if (now - g_desktops[i].seen > now - oldest->seen) {
			oldest = &g_desktops[i];
		}
	}
	if (oldest->host) {
		CloseHandle(oldest->host);
	}
	*oldest = (desktop_seen){.seen = now, .found = now};
	wcsncpy(oldest->name, name, 63);
	return oldest;
}

/* Whether a host is started on the desktop now: not as it appears, while Wine's desktop process may
 * still be making it (a program started on it then is ended); again a while after its host ended,
 * soon when that one failed. */
static int may_start(desktop_seen *d, DWORD now) {
	if (now - d->seen < SETTLE_MS) {
		return 0;
	}
	if (d->host) {
		DWORD code = STILL_ACTIVE;
		GetExitCodeProcess(d->host, &code);
		if (code == STILL_ACTIVE || now - d->started < (code ? RETRY_MS : START_AGAIN_MS)) {
			return 0;
		}
		CloseHandle(d->host);
		d->host = NULL;
	}
	return 1;
}

static BOOL CALLBACK each_desktop(LPWSTR name, LPARAM unused) {
	(void)unused;
	wchar_t one[96], desktop[80];
	if (!_wcsicmp(name, L"Default") || wcslen(name) > 63) {
		return TRUE;
	}
	host_one_name(name, one);
	DWORD now = GetTickCount();
	desktop_seen *d = seen_desktop(name, now);
	HANDLE running = OpenMutexW(SYNCHRONIZE, FALSE, one);
	if (running) {
		CloseHandle(running);
		return TRUE;
	}
	if (!may_start(d, now)) {
		return TRUE;
	}
	static wchar_t line[4096];
	_snwprintf(desktop, ARRAYSIZE(desktop) - 1, L"WinSta0\\%ls", name);
	desktop[ARRAYSIZE(desktop) - 1] = 0;
	STARTUPINFOW start = {sizeof(start)};
	PROCESS_INFORMATION started;
	start.lpDesktop = desktop;
	if (_snwprintf(line, ARRAYSIZE(line) - 1, L"%ls --on-station --desktop", GetCommandLineW()) > 0 &&
		CreateProcessW(NULL, line, NULL, NULL, FALSE, 0, NULL, NULL, &start, &started)) {
		CloseHandle(started.hThread);
		d->host = started.hProcess, d->started = now;
	}
	return TRUE;
}

void host_serve_desktops(void) {
	EnumDesktopsW(GetProcessWindowStation(), each_desktop, 0);
}

typedef struct {
	DWORD *ours;
	int count;
	int found;
} windows_seen;

static BOOL CALLBACK each_window(HWND w, LPARAM asked) {
	windows_seen *seen = (windows_seen *)asked;
	DWORD pid = 0;
	GetWindowThreadProcessId(w, &pid);
	int ours = 0;
	for (int i = 0; i < seen->count && !ours; i++) {
		ours = seen->ours[i] == pid;
	}
	seen->found = !ours;
	return ours;
}

int host_users_window_here(void) {
	HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
	if (snapshot == INVALID_HANDLE_VALUE) {
		return 1;
	}
	/* Windows of Wine's own processes and of hosts are not a program's of the user's. */
	DWORD ours[256];
	int count = 0;
	PROCESSENTRY32W entry = {0};
	entry.dwSize = sizeof(entry);
	for (BOOL more = Process32FirstW(snapshot, &entry); more && count < (int)ARRAYSIZE(ours); more = Process32NextW(snapshot, &entry)) {
		if (host_is_wine_own(entry.szExeFile)) {
			ours[count++] = entry.th32ProcessID;
		}
	}
	CloseHandle(snapshot);
	windows_seen seen = {ours, count, 0};
	/* The main thread's desktop, read without being taken by the thread. */
	EnumDesktopWindows(GetThreadDesktop(GetCurrentThreadId()), each_window, (LPARAM)&seen);
	return seen.found;
}

