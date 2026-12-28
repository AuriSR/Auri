/* auri-espeak-voice: eSpeak NG's library speaking one message for Auri, as
 * eSpeak NG's own program does (the same settings, by the same letters), and
 * telling where the message's marks are in its sound, which the program
 * cannot: NVDA's eSpeak NG reports its index marks the same way.
 *
 *   auri-espeak-voice -v VOICE -s RATE -p PITCH -P RANGE -a VOLUME -k CAPITALS [--punct] [-z]
 *
 * The message is read whole from the standard input, in SSML (UTF-8), its
 * marks as SSML's: <mark name="N"/>, N a number. What is written to the
 * standard output, all numbers little-endian:
 *   'R' u32         the rate of the sound, in samples a second; first, once
 *   'A' u32 n, n*i16  sound, one channel
 *   'M' u32         mark N: the sound before it is written, that after it not yet
 * It ends when the message is spoken, or as soon as nothing reads it.
 */
#include <espeak-ng/speak_lib.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* The most of a message read. */
#define MOST_TEXT (4 * 1024 * 1024)
/* The most digits of a mark's number. */
#define MOST_DIGITS 10

static int g_rate;
/* Samples written so far. */
static long long g_written;
static int g_broken;
/* The marks the message holds, in their order, as Auri wrote them: no other is told, and each once. */
static unsigned long *g_marks;
static size_t g_mark_count;
/* How many of them were told. */
static size_t g_told;

static void put_u32(uint32_t v) {
	unsigned char b[4] = {v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, (v >> 24) & 0xFF};
	if (fwrite(b, 1, 4, stdout) != 4) {
		g_broken = 1;
	}
}

static void put_tag(char tag) {
	if (fputc(tag, stdout) == EOF) {
		g_broken = 1;
	}
}

static void put_sound(const short *wav, int n) {
	if (n <= 0) {
		return;
	}
	put_tag('A');
	put_u32((uint32_t)n);
	for (int i = 0; i < n && !g_broken; i++) {
		uint16_t s = (uint16_t)wav[i];
		unsigned char b[2] = {s & 0xFF, s >> 8};
		if (fwrite(b, 1, 2, stdout) != 2) {
			g_broken = 1;
		}
	}
	g_written += n;
}

/* The number of a mark: at most MOST_DIGITS digits and nothing after them, read no further than that. -1 when it is none. */
static long long mark_number(const char *name) {
	unsigned long long number = 0;
	for (int i = 0; i <= MOST_DIGITS; i++) {
		char c = name[i];
		if (c == 0) {
			return i > 0 ? (long long)number : -1;
		}
		if (c < '0' || c > '9' || i == MOST_DIGITS) {
			return -1;
		}
		number = number * 10 + (unsigned long long)(c - '0');
	}
	return -1;
}

/* The place of the mark `number` among those not told yet; -1 when it is none of them. */
static long long waiting(long long number) {
	for (size_t i = g_told; i < g_mark_count; i++) {
		if ((long long)g_marks[i] == number) {
			return (long long)i;
		}
	}
	return -1;
}

/* Tell the marks before the place `end`. eSpeak NG loses one now and then
 * (before a number in Hindi or Korean, after an emoji) and tells the one
 * before it twice: whoever hears of a mark has passed all that come before
 * it, as NVDA's speech manager takes it too. */
static void tell_marks(size_t end) {
	for (; g_told < end; g_told++) {
		put_tag('M');
		put_u32((uint32_t)g_marks[g_told]);
	}
}

/* The marks of the message (<mark name="N"/>, as Auri writes them), kept in g_marks. */
static void keep_marks(const char *text) {
	static const char opening[] = "<mark name=\"";
	size_t count = 0;
	for (const char *at = strstr(text, opening); at; at = strstr(at + 1, opening)) {
		count++;
	}
	g_marks = count ? malloc(count * sizeof(*g_marks)) : NULL;
	if (!g_marks) {
		return;
	}
	for (const char *at = strstr(text, opening); at; at = strstr(at + 1, opening)) {
		const char *digits = at + sizeof(opening) - 1;
		unsigned long long number = 0;
		int i = 0;
		for (; i < MOST_DIGITS && digits[i] >= '0' && digits[i] <= '9'; i++) {
			number = number * 10 + (unsigned long long)(digits[i] - '0');
		}
		if (i > 0 && digits[i] == '"') {
			g_marks[g_mark_count++] = (unsigned long)number;
		}
	}
}

/* What eSpeak NG would take for its own commands is made a blank: the
 * character 1 begins a command inside the text (to change the rate, the
 * volume, or to raise a mark of no name), as NVDA's eSpeak NG removes it.
 * Auri sends none; whatever sent this one, none is acted on. In UTF-8 no
 * other character holds these bytes. */
static void blank_controls(char *text, size_t length) {
	for (size_t i = 0; i < length; i++) {
		unsigned char c = (unsigned char)text[i];
		if (c > 0 && c < 0x20 && c != '\n' && c != '\t' && c != '\r') {
			text[i] = ' ';
		}
	}
}

/* The sound of this call, with the marks within it where they are (as NVDA places them: by their time). */
static int spoken(short *wav, int n, espeak_EVENT *events) {
	/* Where this call's sound begins: what is written of it moves g_written on. */
	long long origin = g_written;
	int from = 0;
	for (espeak_EVENT *e = events; e && e->type != espeakEVENT_LIST_TERMINATED; e++) {
		if (e->type != espeakEVENT_MARK || !e->id.name) {
			continue;
		}
		long long mark = mark_number(e->id.name);
		long long place = mark < 0 ? -1 : waiting(mark);
		if (place < 0) {
			continue;
		}
		long long at = (long long)e->audio_position * g_rate / 1000 - origin;
		int here = at < from ? from : at > n ? n : (int)at;
		if (wav) {
			put_sound(wav + from, here - from);
		}
		from = here;
		tell_marks((size_t)place + 1);
	}
	if (wav) {
		put_sound(wav + from, n - from);
	}
	fflush(stdout);
	/* Nobody reads it any more: stopped. */
	return g_broken ? 1 : 0;
}

static const char *value(int argc, char **argv, const char *name) {
	for (int i = 1; i + 1 < argc; i++) {
		if (!strcmp(argv[i], name)) {
			return argv[i + 1];
		}
	}
	return NULL;
}

static int has(int argc, char **argv, const char *name) {
	for (int i = 1; i < argc; i++) {
		if (!strcmp(argv[i], name)) {
			return 1;
		}
	}
	return 0;
}

static void set(espeak_PARAMETER which, const char *given) {
	if (given) {
		espeak_SetParameter(which, atoi(given), 0);
	}
}

int main(int argc, char **argv) {
	char *text = malloc(MOST_TEXT + 1);
	size_t length = 0, got;
	if (!text) {
		return 1;
	}
	while (length < MOST_TEXT && (got = fread(text + length, 1, MOST_TEXT - length, stdin)) > 0) {
		length += got;
	}
	text[length] = 0;
	blank_controls(text, length);
	keep_marks(text);
	g_rate = espeak_Initialize(AUDIO_OUTPUT_SYNCHRONOUS, 100, NULL, espeakINITIALIZE_DONT_EXIT);
	if (g_rate <= 0) {
		return 2;
	}
	espeak_SetSynthCallback(spoken);
	/* As eSpeak NG's program sets its voice: by name, else by language. */
	const char *voice = value(argc, argv, "-v");
	if (voice && espeak_SetVoiceByName(voice) != EE_OK) {
		espeak_VOICE wanted;
		memset(&wanted, 0, sizeof(wanted));
		wanted.languages = voice;
		espeak_SetVoiceByProperties(&wanted);
	}
	set(espeakRATE, value(argc, argv, "-s"));
	set(espeakPITCH, value(argc, argv, "-p"));
	set(espeakRANGE, value(argc, argv, "-P"));
	set(espeakVOLUME, value(argc, argv, "-a"));
	set(espeakCAPITALS, value(argc, argv, "-k"));
	if (has(argc, argv, "--punct")) {
		espeak_SetParameter(espeakPUNCTUATION, espeakPUNCT_ALL, 0);
	}
	put_tag('R');
	put_u32((uint32_t)g_rate);
	unsigned int flags = espeakCHARS_UTF8 | espeakSSML | espeakPHONEMES | (has(argc, argv, "-z") ? 0 : espeakENDPAUSE);
	espeak_Synth(text, length + 1, 0, POS_CHARACTER, 0, flags, NULL, NULL);
	espeak_Synchronize();
	tell_marks(g_mark_count);
	fflush(stdout);
	espeak_Terminate();
	free(text);
	free(g_marks);
	return g_broken ? 3 : 0;
}
