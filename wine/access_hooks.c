/*
 * The host's hook library (hook.c) put into programs: a WH_CALLWNDPROC
 * hook on the thread of the window in front, which Wine calls in that
 * thread with the library loaded into the program. A library of 64 bits
 * cannot be loaded into a program of 32, nor one of 32 into one of 64: a
 * host of 64 bits has a helper of 32 (auri-wine-host32.exe --hooks, beside
 * it) hook the programs of 32 bits for it. What the library reads it tells
 * the host's window (access_menu.c) whichever width it is.
 */
#include "access.h"
#include "menu.h"

#include <string.h>
#include <wchar.h>

/* Threads hooked at once. */
#define HOOKS 32
/* Asked of the helper: hook the thread (wParam). */
#define WM_HOOK_THREAD (WM_APP + 9)

static HOOKPROC g_hook, g_key_hook;
static HMODULE g_library;
static struct {
	DWORD thread;
	HANDLE handle;
	HHOOK hook, keys;
} g_hooks[HOOKS];
/* The helper of 32 bits, of a host of 64. */
static PROCESS_INFORMATION g_helper;

/* A file beside this program: false when its path is too long. */
static int beside(const wchar_t *name, wchar_t *path) {
	DWORD n = GetModuleFileNameW(NULL, path, MAX_PATH);
	wchar_t *slash = n && n < MAX_PATH ? wcsrchr(path, L'\\') : NULL;
	if (!slash || (size_t)(slash + 1 - path) + wcslen(name) >= MAX_PATH) {
		return 0;
	}
	wcscpy(slash + 1, name);
	return 1;
}

static void load(void) {
	wchar_t path[MAX_PATH];
	if (!g_library && beside(sizeof(void *) == 8 ? L"auri-wine-hook64.dll" : L"auri-wine-hook32.dll", path)) {
		g_library = LoadLibraryW(path);
		g_hook = g_library ? (HOOKPROC)(void (*)(void))GetProcAddress(g_library, AURI_MENU_HOOK) : NULL;
		g_key_hook = g_library ? (HOOKPROC)(void (*)(void))GetProcAddress(g_library, AURI_KEY_HOOK) : NULL;
	}
}

/* Set by Wine as the prefix shuts down. */
static HANDLE g_shutdown;

void access_hooks_shutdown_event(HANDLE shutdown) {
	g_shutdown = shutdown;
}

static int signaled(HANDLE h) {
	return h && WaitForSingleObject(h, 0) == WAIT_OBJECT_0;
}

/* Taking a hook off the thread of a program that ended, or while the prefix shuts down, hangs in Wine:
 * such a hook is only forgotten, and goes with its thread. */
static void unhook_all(void) {
	for (int i = 0; i < HOOKS; i++) {
		if (g_hooks[i].hook) {
			if (!signaled(g_shutdown) && !signaled(g_hooks[i].handle)) {
				UnhookWindowsHookEx(g_hooks[i].hook);
				if (g_hooks[i].keys) {
					UnhookWindowsHookEx(g_hooks[i].keys);
				}
			}
			CloseHandle(g_hooks[i].handle);
		}
	}
	memset(g_hooks, 0, sizeof(g_hooks));
}

static void hook_thread(DWORD thread) {
	int free_at = -1;
	for (int i = 0; i < HOOKS; i++) {
		if (g_hooks[i].hook && WaitForSingleObject(g_hooks[i].handle, 0) == WAIT_OBJECT_0) {
			/* Its thread has ended: its hook went with it. */
			CloseHandle(g_hooks[i].handle);
			g_hooks[i].hook = g_hooks[i].keys = NULL;
		}
		if (g_hooks[i].hook && g_hooks[i].thread == thread) {
			return;
		}
		if (!g_hooks[i].hook && free_at < 0) {
			free_at = i;
		}
	}
	HANDLE handle = OpenThread(SYNCHRONIZE, FALSE, thread);
	HHOOK hook = g_hook && free_at >= 0 && handle ? SetWindowsHookExW(WH_CALLWNDPROC, g_hook, g_library, thread) : NULL;
	if (!hook) {
		if (handle) {
			CloseHandle(handle);
		}
		return;
	}
	g_hooks[free_at].thread = thread;
	g_hooks[free_at].handle = handle;
	g_hooks[free_at].hook = hook;
	g_hooks[free_at].keys = g_key_hook ? SetWindowsHookExW(WH_KEYBOARD, g_key_hook, g_library, thread) : NULL;
}

/* A program of another width than this one: one is emulated (WoW64) and the other is not. */
static int other_width(DWORD pid) {
	HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
	BOOL wow = FALSE, own = FALSE;
	int other = !process || !IsWow64Process(process, &wow) || !IsWow64Process(GetCurrentProcess(), &own) || !wow != !own;
	if (process) {
		CloseHandle(process);
	}
	return other;
}

static void stop_helper(void) {
	if (g_helper.hProcess) {
		PostThreadMessageW(g_helper.dwThreadId, WM_QUIT, 0, 0);
		CloseHandle(g_helper.hProcess);
		CloseHandle(g_helper.hThread);
	}
	memset(&g_helper, 0, sizeof(g_helper));
}

/* The helper running, started when it is not: false when it cannot be. */
static int helper(void) {
	if (g_helper.hProcess && WaitForSingleObject(g_helper.hProcess, 0) == WAIT_TIMEOUT) {
		return 1;
	}
	stop_helper();
	wchar_t path[MAX_PATH], line[MAX_PATH + 40];
	if (!beside(L"auri-wine-host32.exe", path) || GetFileAttributesW(path) == INVALID_FILE_ATTRIBUTES) {
		return 0;
	}
	_snwprintf(line, ARRAYSIZE(line), L"\"%ls\" --hooks %lu", path, GetCurrentProcessId());
	line[ARRAYSIZE(line) - 1] = 0;
	STARTUPINFOW start = {sizeof(start)};
	if (!CreateProcessW(path, line, NULL, NULL, FALSE, 0, NULL, NULL, &start, &g_helper)) {
		memset(&g_helper, 0, sizeof(g_helper));
		return 0;
	}
	/* Until it waits for what it is asked: asked before, it would not be there to be. */
	WaitForInputIdle(g_helper.hProcess, 2000);
	return 1;
}

void access_hooks_start(void) {
	load();
}

void access_hooks_stop(void) {
	unhook_all();
	stop_helper();
}

void access_menu_watch(HWND front) {
	DWORD pid = 0, thread = GetWindowThreadProcessId(front, &pid);
	if (!thread) {
		return;
	}
	if (!other_width(pid)) {
		hook_thread(thread);
	} else if (sizeof(void *) == 8 && helper()) {
		PostThreadMessageW(g_helper.dwThreadId, WM_HOOK_THREAD, thread, 0);
	}
}

int access_hooks_helper(DWORD parent) {
	HANDLE host = OpenProcess(SYNCHRONIZE, FALSE, parent);
	if (!host) {
		return 1;
	}
	load();
	MSG m;
	/* Its queue, before the host is told it is idle. */
	PeekMessageW(&m, NULL, 0, 0, PM_NOREMOVE);
	int going = 1;
	while (going && MsgWaitForMultipleObjects(1, &host, FALSE, INFINITE, QS_ALLINPUT) != WAIT_OBJECT_0) {
		while (PeekMessageW(&m, NULL, 0, 0, PM_REMOVE)) {
			if (m.message == WM_QUIT) {
				going = 0;
			} else if (m.message == WM_HOOK_THREAD && !m.hwnd) {
				hook_thread((DWORD)m.wParam);
			} else {
				DispatchMessageW(&m);
			}
		}
	}
	unhook_all();
	CloseHandle(host);
	return 0;
}
