/*
 * A program written for NVDA, for the Wine scenario: it looks for NVDA as
 * Tolk does (its window, the screen reader flag), binds NVDA's endpoint as
 * NVDA's client library does, and calls each of NVDA's methods, printing
 * what each answered. Built with the client stubs widl makes of Auri's IDL,
 * which hold the bindings.
 */
#include "nvda_controller.h"

#include <stdio.h>

void __RPC_FAR *__RPC_USER midl_user_allocate(size_t size) {
	return malloc(size);
}

void __RPC_USER midl_user_free(void *p) {
	free(p);
}

static void bind_to_nvda(void) {
	DWORD session = 0;
	ProcessIdToSessionId(GetCurrentProcessId(), &session);
	wchar_t desktop[64] = L"Default";
	GetUserObjectInformationW(GetThreadDesktop(GetCurrentThreadId()), UOI_NAME, desktop, sizeof(desktop), NULL);
	wchar_t binding[128];
	_snwprintf(binding, ARRAYSIZE(binding), L"ncalrpc:[NvdaCtlr.%lu.%ls]", (unsigned long)session, desktop);
	RpcBindingFromStringBindingW((RPC_WSTR)binding, &nvdaControllerBindingHandle);
	RpcBindingFromStringBindingW((RPC_WSTR)binding, &nvdaController2BindingHandle);
	RpcBindingFromStringBindingW((RPC_WSTR)binding, &nvdaController3BindingHandle);
}

int wmain(void) {
	setvbuf(stdout, NULL, _IONBF, 0);
	/* Auri finds the prefix and starts its host: up to twenty seconds. */
	HWND nvda = NULL;
	for (int i = 0; i < 200 && !nvda; i++) {
		nvda = FindWindowW(L"wxWindowClassNR", L"NVDA");
		if (!nvda) {
			Sleep(100);
		}
	}
	printf("NVDA window: %s\n", nvda ? "found" : "not found");
	BOOL flag = FALSE;
	SystemParametersInfoW(SPI_GETSCREENREADER, 0, &flag, 0);
	printf("screen reader flag: %s\n", flag ? "on" : "off");
	if (!nvda) {
		return 1;
	}
	bind_to_nvda();
	printf("testIfRunning: %lu\n", (unsigned long)rpc_testIfRunning());
	printf("speakText: %lu\n", (unsigned long)rpc_speakText(L"Hello from a Windows program"));
	Sleep(800);
	printf("brailleMessage: %lu\n", (unsigned long)rpc_brailleMessage(L"Braille from a Windows program"));
	Sleep(800);
	DWORD before = GetTickCount();
	error_status_t spoken = rpc_speakSsml(L"<speak>Spoken from <emphasis>SSML</emphasis> &amp; waited for</speak>", SYMBOL_LEVEL_UNCHANGED, SPEECH_PRIORITY_NORMAL, FALSE);
	printf("speakSsml, waited for: %lu (%s)\n", (unsigned long)spoken, GetTickCount() - before >= 100 ? "after it was spoken" : "at once");
	/* NVDA's symbol level of SSML: every symbol said; one NVDA does not have is refused. */
	printf("speakSsml, all symbols: %lu\n", (unsigned long)rpc_speakSsml(L"<speak>Yes, sir!</speak>", SYMBOL_LEVEL_ALL, SPEECH_PRIORITY_NORMAL, TRUE));
	printf("speakSsml, no such level: %lu\n", (unsigned long)rpc_speakSsml(L"<speak>No</speak>", (SYMBOL_LEVEL)7, SPEECH_PRIORITY_NORMAL, TRUE));
	Sleep(800);
	/* Each called before what it gives is printed: arguments are evaluated in no set order. */
	boolean speaking = 77;
	error_status_t status = rpc_isSpeaking(&speaking);
	printf("isSpeaking: %lu, %s\n", (unsigned long)status, speaking == 77 ? "no answer" : speaking ? "speaking" : "silent");
	unsigned long pid = 0;
	status = rpc_getProcessId(&pid);
	printf("getProcessId: %lu, %s\n", (unsigned long)status, pid ? "a process" : "none");
	printf("cancelSpeech: %lu\n", (unsigned long)rpc_cancelSpeech());
	return 0;
}
