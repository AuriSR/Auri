/*
 * Auri's client library for programs written for NVDA, run under Wine, that
 * bring none of their own (nvdaControllerClient.dll, and the names Tolk
 * looks for, nvdaControllerClient64.dll and nvdaControllerClient32.dll): it
 * gives NVDA's functions, by NVDA's names, and calls Auri's host as NVDA's
 * own client calls NVDA (ncalrpc, `NvdaCtlr.<session>.<desktop>`).
 *
 * Where it does better than NVDA's own under Wine: SSML waited for has its
 * marks told to the program's callback as they are reached (NVDA calls the
 * client back during speakSsml, which Wine's RPC cannot; the host tells them
 * on calls of Auri's own, host_marks.c), and a call made while no screen
 * reader is there says so rather than 0 (with nothing listening, Wine's RPC
 * would raise an exception in the program: the library asks only while the
 * host shows NVDA's window).
 */
#include "nvda_controller.h"
#include "host.h"

#include <stdlib.h>
#include <wchar.h>

/* What Auri finds this library by in a prefix, to replace or take out only its own. */
__attribute__((used)) const char auri_client_mark[] = "Auri's client library for programs written for NVDA";

typedef error_status_t(__stdcall *mark_reached)(const wchar_t *mark);
static mark_reached volatile g_reached;

void __RPC_FAR *__RPC_USER midl_user_allocate(size_t size) {
	return malloc(size);
}

void __RPC_USER midl_user_free(void *p) {
	free(p);
}

/* Bound on a thread of its own: the loader's lock is held in DllMain, and asking the desktop's name may wait. */
static DWORD WINAPI bind_thread(void *unused) {
	(void)unused;
	DWORD session = 0;
	ProcessIdToSessionId(GetCurrentProcessId(), &session);
	wchar_t desktop[64] = L"Default";
	GetUserObjectInformationW(GetThreadDesktop(GetCurrentThreadId()), UOI_NAME, desktop, sizeof(desktop), NULL);
	wchar_t binding[160];
	_snwprintf(binding, ARRAYSIZE(binding), L"ncalrpc:[NvdaCtlr.%lu.%ls]", (unsigned long)session, desktop);
	binding[ARRAYSIZE(binding) - 1] = 0;
	handle_t *handles[] = {&nvdaControllerBindingHandle, &nvdaController2BindingHandle, &nvdaController3BindingHandle, &auriMarksBindingHandle};
	for (size_t i = 0; i < ARRAYSIZE(handles); i++) {
		RpcBindingFromStringBindingW((RPC_WSTR)binding, handles[i]);
	}
	return 0;
}

static INIT_ONCE g_bound = INIT_ONCE_STATIC_INIT;

static BOOL CALLBACK bind_once(INIT_ONCE *once, void *parameter, void **context) {
	(void)once, (void)parameter, (void)context;
	HANDLE thread = CreateThread(NULL, 0, bind_thread, NULL, 0, NULL);
	if (thread) {
		WaitForSingleObject(thread, INFINITE);
		CloseHandle(thread);
	}
	return TRUE;
}

/* NVDA's window, which Auri's host shows while Auri is there: none, no call. */
static HWND screen_reader(void) {
	HWND window = FindWindowW(L"wxWindowClassNR", L"NVDA");
	if (window) {
		InitOnceExecuteOnce(&g_bound, bind_once, NULL, NULL);
	}
	return window;
}

BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, void *reserved) {
	(void)instance;
	/* Freed only when the program unloads the library: a program that ends lets Windows free them. */
	if (reason == DLL_PROCESS_DETACH && !reserved) {
		handle_t *handles[] = {&nvdaControllerBindingHandle, &nvdaController2BindingHandle, &nvdaController3BindingHandle, &auriMarksBindingHandle};
		for (size_t i = 0; i < ARRAYSIZE(handles); i++) {
			if (*handles[i]) {
				RpcBindingFree(handles[i]);
			}
		}
	}
	return TRUE;
}

error_status_t __stdcall nvdaController_testIfRunning(void) {
	return screen_reader() ? rpc_testIfRunning() : HOST_GONE;
}

error_status_t __stdcall nvdaController_speakText(const wchar_t *text) {
	return screen_reader() ? rpc_speakText(text) : HOST_GONE;
}

error_status_t __stdcall nvdaController_cancelSpeech(void) {
	return screen_reader() ? rpc_cancelSpeech() : HOST_GONE;
}

error_status_t __stdcall nvdaController_brailleMessage(const wchar_t *message) {
	return screen_reader() ? rpc_brailleMessage(message) : HOST_GONE;
}

error_status_t __stdcall nvdaController_getProcessId(unsigned long *pid) {
	return screen_reader() ? rpc_getProcessId(pid) : HOST_GONE;
}

error_status_t __stdcall nvdaController_isSpeaking(boolean *speaking) {
	return screen_reader() ? rpc_isSpeaking(speaking) : HOST_GONE;
}

error_status_t __stdcall nvdaController_setOnSsmlMarkReachedCallback(mark_reached callback) {
	InterlockedExchangePointer((void *volatile *)&g_reached, (void *)callback);
	return 0;
}

/* SSML waited for, its marks told to the callback as they are reached. */
static error_status_t speak_marked(const wchar_t *ssml, SYMBOL_LEVEL level, SPEECH_PRIORITY priority) {
	unsigned long call = 0;
	error_status_t status = rpc_speakSsmlMarked(ssml, level, priority, &call);
	while (status == 0) {
		wchar_t mark[1024];
		status = rpc_nextMark(call, mark);
		mark_reached reached = (mark_reached)InterlockedCompareExchangePointer((void *volatile *)&g_reached, NULL, NULL);
		if (status == 0 && reached) {
			reached(mark);
		}
	}
	return status == ERROR_NO_MORE_ITEMS ? 0 : status;
}

error_status_t __stdcall nvdaController_speakSsml(const wchar_t *ssml, const SYMBOL_LEVEL symbolLevel, const SPEECH_PRIORITY priority, const boolean asynchronous) {
	HWND window = screen_reader();
	if (!window) {
		return HOST_GONE;
	}
	/* NVDA calls no callback for SSML not waited for. A host before marks were told has no such calls. */
	if (!asynchronous && g_reached && ssml && wcsstr(ssml, L"<mark") && GetPropW(window, HOST_TELLS_MARKS)) {
		return speak_marked(ssml, symbolLevel, priority);
	}
	return rpc_speakSsml(ssml, symbolLevel, priority, asynchronous);
}
