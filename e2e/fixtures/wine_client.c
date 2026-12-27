/*
 * A program written for NVDA that brings no client library of NVDA's, for
 * the Wine scenario: it loads nvdaControllerClient.dll from the system's
 * directories, where Auri puts its own, and calls it as NVDA's, printing
 * what each call answered and each mark of SSML as its callback is told it.
 */
#include <windows.h>
#include <rpc.h>

#include <stdio.h>

typedef error_status_t(__stdcall *no_arguments)(void);
typedef error_status_t(__stdcall *with_text)(const wchar_t *);
typedef error_status_t(__stdcall *mark_reached)(const wchar_t *);
typedef error_status_t(__stdcall *set_callback)(mark_reached);
typedef error_status_t(__stdcall *speak_ssml)(const wchar_t *, int, int, boolean);

static int g_marks;

static error_status_t __stdcall reached(const wchar_t *mark) {
	g_marks++;
	printf("mark reached: %ls\n", mark);
	return 0;
}

int wmain(void) {
	setvbuf(stdout, NULL, _IONBF, 0);
	/* Auri finds the prefix, puts its library there and starts its host: up to twenty seconds. */
	HWND nvda = NULL;
	for (int i = 0; i < 200 && !nvda; i++) {
		nvda = FindWindowW(L"wxWindowClassNR", L"NVDA");
		if (!nvda) {
			Sleep(100);
		}
	}
	printf("NVDA window: %s\n", nvda ? "found" : "not found");
	HMODULE library = LoadLibraryW(L"nvdaControllerClient.dll");
	printf("client library: %s\n", library ? "loaded from the system's directory" : "none");
	if (!nvda || !library) {
		return 1;
	}
	no_arguments test_if_running = (no_arguments)(void *)GetProcAddress(library, "nvdaController_testIfRunning");
	with_text speak_text = (with_text)(void *)GetProcAddress(library, "nvdaController_speakText");
	set_callback set_reached = (set_callback)(void *)GetProcAddress(library, "nvdaController_setOnSsmlMarkReachedCallback");
	speak_ssml ssml = (speak_ssml)(void *)GetProcAddress(library, "nvdaController_speakSsml");
	if (!test_if_running || !speak_text || !set_reached || !ssml) {
		printf("NVDA's functions: missing\n");
		return 1;
	}
	printf("testIfRunning: %lu\n", (unsigned long)test_if_running());
	printf("speakText: %lu\n", (unsigned long)speak_text(L"Spoken through the system's client library"));
	Sleep(800);
	printf("setOnSsmlMarkReachedCallback: %lu\n", (unsigned long)set_reached(reached));
	/* Waited for: each mark told as the text before it has been spoken, then the call ends. */
	error_status_t status = ssml(L"<speak>The first part<mark name=\"one\"/> and the second<mark name='two'/> the end</speak>", -1, 0, FALSE);
	printf("speakSsml with marks, waited for: %lu, %d marks before it ended\n", (unsigned long)status, g_marks);
	/* Not waited for: NVDA tells no marks. */
	status = ssml(L"<speak>Not waited for<mark name=\"three\"/></speak>", -1, 0, TRUE);
	Sleep(800);
	printf("speakSsml with marks, not waited for: %lu, %d marks\n", (unsigned long)status, g_marks);
	FreeLibrary(library);
	return 0;
}
