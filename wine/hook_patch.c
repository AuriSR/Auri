/* Changing a function of UI Automation's in the program, for the hook
 * library (hook_uia.c, hook_note.c), guarded against the program's other
 * threads.
 *
 * Its first instructions are written over with a jump while the program's
 * other threads are held still, and only when none of them is in those
 * instructions: one held halfway through them would go on into a jump half
 * written. A function changed for a moment (to have a window's root of it)
 * is changed by one thread at a time; another thread of the program that
 * calls it in that moment comes to the library, waits until it is the
 * function again, and has its own answer of it. It waits taking the
 * messages sent to it, as the thread that changed it may be sending it one.
 */
#include <windows.h>
#include <tlhelp32.h>
#include <stdint.h>
#include <string.h>

#if defined(__x86_64__)
#define PATCH 12
#else
#define PATCH 5
#endif
/* Threads held still, at most; how long another thread waits for a function changed for a moment. */
#define MOST_THREADS 512
#define WAIT_MS 2000

/* One thread writes at a time: two holding each other still would stay so. */
static volatile LONG g_writing;
/* Held alone while a function is changed for a moment; shared by the threads that call it meanwhile, once it is
 * the function again, while they do. */
static SRWLOCK g_lent = SRWLOCK_INIT;
static HANDLE g_held[MOST_THREADS];
static DWORD g_ids[MOST_THREADS];

/* The first instructions of a function at `at` that make it go to `to`. */
static void jump_to(BYTE *at, void *to, BYTE jump[PATCH]) {
#if defined(__x86_64__)
	/* mov rax, to; jmp rax */
	(void)at;
	jump[0] = 0x48, jump[1] = 0xB8;
	memcpy(jump + 2, &to, sizeof(to));
	jump[10] = 0xFF, jump[11] = 0xE0;
#else
	/* jmp to */
	int32_t by = (int32_t)((BYTE *)to - (at + PATCH));
	jump[0] = 0xE9;
	memcpy(jump + 1, &by, sizeof(by));
#endif
}

static void let_go(int n) {
	while (n > 0) {
		HANDLE t = g_held[--n];
		ResumeThread(t);
		CloseHandle(t);
	}
}

/* The program's other threads, held still: their number, or -1 when one is in the bytes at `at` (all let go).
 * They are listed before any is held: one held may hold what listing them takes. */
static int hold_still(const BYTE *at) {
	HANDLE all = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
	THREADENTRY32 entry;
	DWORD pid = GetCurrentProcessId(), self = GetCurrentThreadId();
	int listed = 0, n = 0;
	if (all == INVALID_HANDLE_VALUE) {
		return 0;
	}
	entry.dwSize = sizeof(entry);
	for (BOOL more = Thread32First(all, &entry); more && listed < MOST_THREADS; more = Thread32Next(all, &entry)) {
		if (entry.th32OwnerProcessID == pid && entry.th32ThreadID != self) {
			g_ids[listed++] = entry.th32ThreadID;
		}
	}
	CloseHandle(all);
	for (int i = 0; i < listed; i++) {
		HANDLE t = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT, FALSE, g_ids[i]);
		if (!t) {
			continue;
		}
		if (SuspendThread(t) == (DWORD)-1) {
			CloseHandle(t);
			continue;
		}
		g_held[n++] = t;
		/* Asked where it is, it is still once answered. */
		CONTEXT c;
		memset(&c, 0, sizeof(c));
		c.ContextFlags = CONTEXT_CONTROL;
		if (GetThreadContext(t, &c)) {
#if defined(__x86_64__)
			ULONG_PTR ip = (ULONG_PTR)c.Rip;
#else
			ULONG_PTR ip = (ULONG_PTR)c.Eip;
#endif
			if (ip >= (ULONG_PTR)at && ip < (ULONG_PTR)at + PATCH) {
				let_go(n);
				return -1;
			}
		}
	}
	return n;
}

/* The bytes at `at` written as `bytes`, with no other thread in them. Writing them back must happen: it is tried
 * until it is done. */
static int write_code(BYTE *at, const BYTE *bytes, int must) {
	DWORD was;
	int done = 0;
	while (InterlockedCompareExchange(&g_writing, 1, 0)) {
		Sleep(1);
	}
	if (VirtualProtect(at, PATCH, PAGE_EXECUTE_READWRITE, &was)) {
		for (;;) {
			int n = hold_still(at);
			if (n >= 0) {
				memcpy(at, bytes, PATCH);
				let_go(n);
				done = 1;
				break;
			}
			if (!must) {
				break;
			}
			Sleep(0);
		}
		FlushInstructionCache(GetCurrentProcess(), at, PATCH);
		VirtualProtect(at, PATCH, was, &was);
	}
	InterlockedExchange(&g_writing, 0);
	return done;
}

static BYTE *function_of(const char *name) {
	HMODULE core = GetModuleHandleW(L"uiautomationcore.dll");
	return core ? (BYTE *)(void *)GetProcAddress(core, name) : NULL;
}

/* Kept loaded while the program runs: a function leads here. */
static int pinned(void) {
	HMODULE self = NULL;
	return GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, (LPCWSTR)(void *)pinned, &self);
}

/* The function `name` of UI Automation's made to lead to `to` for as long as the program runs. */
int hook_take(const char *name, void *to) {
	BYTE *at = function_of(name), jump[PATCH];
	if (!at || !pinned()) {
		return 0;
	}
	jump_to(at, to, jump);
	return write_code(at, jump, 0);
}

/* The function `name` made to lead to `to` until patch_give_back; its first bytes kept in `saved` (at least
 * PATCH). NULL when another thread has it changed or calls it now, or a thread is in its first bytes. */
void *patch_lend(const char *name, void *to, BYTE *saved) {
	BYTE *at = function_of(name), jump[PATCH];
	if (!at || !pinned() || !TryAcquireSRWLockExclusive(&g_lent)) {
		return NULL;
	}
	memcpy(saved, at, PATCH);
	jump_to(at, to, jump);
	if (!write_code(at, jump, 0)) {
		ReleaseSRWLockExclusive(&g_lent);
		return NULL;
	}
	return at;
}

void patch_give_back(void *at, const BYTE *saved) {
	write_code((BYTE *)at, saved, 1);
	ReleaseSRWLockExclusive(&g_lent);
}

/* Another thread, come to the library as it calls a function changed for a moment: whether it is the function
 * again (it may be called until patch_called), or 0 when it was not within WAIT_MS. */
int patch_wait(void) {
	DWORD from = GetTickCount();
	while (!TryAcquireSRWLockShared(&g_lent)) {
		MSG m;
		if (GetTickCount() - from >= WAIT_MS) {
			return 0;
		}
		MsgWaitForMultipleObjects(0, NULL, FALSE, 1, QS_SENDMESSAGE);
		PeekMessageW(&m, NULL, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
	}
	return 1;
}

void patch_called(void) {
	ReleaseSRWLockShared(&g_lent);
}
