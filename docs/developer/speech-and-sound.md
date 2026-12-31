# Speech and sound

This page covers what happens between a sentence the state owner decided to
say and the sound the user hears: the speech queue, the pronouncer, the three
synthesizers and how they stand in for each other, Auri's own sounds, and
audio ducking. What to say is decided elsewhere; see [events and
presentation](events-and-presentation.md).

## The crates

- `auri-speech` holds the queue (`queue.rs`), the `Backend` trait
  (`backend.rs`), the Speech Dispatcher backend (`ssip.rs` and its parts) and
  a backend that records instead of speaking (`recording.rs`).
- `auri-espeak` speaks with eSpeak NG without a speech server, and holds the
  player that other built-in synthesizers use too.
- `auri-eloquence` speaks with Eloquence, and `auri-eloquence-engine` is the
  engine.
- `auri-pronounce` turns text into what is spoken: dictionaries, symbols,
  normalization and spelling.
- `auri-sound` plays Auri's sounds and opens the audio output.
- In `crates/auri/src`, `backend.rs` chooses the synthesizer, `pronounce.rs`
  reads the user's pronunciation files, and `ducking.rs` makes other programs
  quieter.

## From the state owner to the queue

Everything of Auri's own goes through `Core::say_spoken` in
`crates/auri-core/src/say.rs`. It applies the speech mode (off, beeps, talk,
on-demand), writes the entry of the output log, and calls
`SpeechHandle::speak`. The log keeps the words as Auri meant them, before
pronunciation, so transcripts in the tests do not depend on the symbol level.

Some of what is spoken is not text: a change of pitch around a capital, a
beep, a pause between two spelled characters. These travel inside the text as
marks, which are Unicode noncharacters (`auri_rules::marks`), because the
words are joined into sentences on the way and a separate list of positions
would have to be carried through every step. `Spoken::unmarked` takes them out
in `say_spoken`. Anything else that shows the words must call
`marks::unmarked` first.

An `Utterance` carries its text, its priority, its group, and byte ranges in
the text: which stretches are in another language, where a pause belongs,
where the index marks are, and where the pitch changes. `SpeechHandle::speak`
runs the pronouncer over it and moves all those ranges to their places in the
new text.

### Going back through what was said

`say_spoken`, and `say_remote` for the speech of another computer, also hand
what they say to `Said` in `said.rs`. It keeps the last of it, as it was given to
speech, in memory only: the commands of the family `said.` say it again, copy it,
record it, or show it in the window of messages. A new thing said brings the
place back to the newest. What must not do that is said with `Said::aside` set:
what these commands say themselves, and the names of the keys pressed.

## The speech queue

`auri_speech::spawn` starts the queue as one task that owns the backend. Auri
does not use the priorities of Speech Dispatcher: they are shared by every
program that speaks, and one of them drops a message whenever anything else is
speaking. The queue hands over one utterance at a time and cancels its own.

There are four priorities:

- `Interrupt` stops what is being spoken and speaks at once.
- `Next` comes after the current utterance and before the rest.
- `Normal` waits its turn.
- `Background` speaks only when nothing else waits.

An utterance may belong to a group. A newer one replaces the waiting ones of
its group and stops the one being spoken, unless the newer one has priority
`Background`; then the current one finishes. Focus announcements form one
group, which is why only the last of twenty controls you tab through is heard
in full.

`must_finish` protects an utterance from newer ones and from keys that silence
speech. Use it only for messages that must be heard, such as those at start
and exit.

Some behaviour of the queue is not visible in its interface:

- It takes all waiting commands before it hands an utterance over, so during
  fast navigation most words never reach the synthesizer.
- `SpeechHandle::speak` never blocks. The queue takes 256 commands and keeps
  64 utterances; past that, the oldest of the lowest priority is dropped.
- New settings reach the backend only between utterances. A backend may have
  to reconnect for them, and would then lose the end of what it is speaking.
- Every utterance has a deadline (`watchdog`), since the end of a message can
  get lost in a speech server. When it passes, the utterance counts as spoken
  and is cancelled as well: speech the queue no longer knows about could not
  be silenced by a key.
- `cancel_all` counts every call. Code that queues a series of utterances
  compares `cancel_epoch` before each one and stops when it has changed.

Each utterance ends with a `Fate`: spoken, cancelled, superseded or failed.
The state owner receives it as a `SpeechEvent`.

## Index marks and say all

An index mark is a number at a byte offset of the text. The queue reports
`SpeechEvent::Mark` when speech reaches it.

Say all uses marks as NVDA does. `crates/auri-core/src/without_pauses.rs`
joins the lines it reads and speaks them up to the last end of a sentence, so
a sentence that goes on in the next line is not cut in two. At most ten lines
wait for an end of a sentence. Each line begins with a mark, and when speech
reaches it, the caret or the reading position moves there. Reading stops when
any of its utterances does not end as spoken. The same code reads documents,
text fields, the Auri Cursor and recognition results.

## The Speech Dispatcher backend

`SsipBackend` speaks the socket protocol directly, over an asynchronous
connection, and starts the server when nothing answers. It uses one priority
class, `MESSAGE`, for everything.

An utterance is handed over as one or more messages: one for each stretch in
another voice, and one after each pause. It ends when its last message has
ended.

These are faults of the server and its modules that the code works around:

- With Speech Dispatcher 0.12.1 and eSpeak NG, speaking or cancelling while
  the server lists its voices sometimes silences it: it goes on accepting
  messages and plays none. Only the queue may therefore ask for voices
  (`SpeechHandle::voices`). It waits until 250 ms (`LIST_QUIET`) after the
  last message, and hands nothing over until the list has come.
- eSpeak NG's list has about fifteen thousand entries, since each voice
  appears once with every variant. `voices::by_variant` separates the two.
- An output module that crashes is not restarted, and clients are not told.
  The queue's deadline covers that.
- Some output modules report no index marks. The first message with a mark
  inside it shows this, and from then on messages for that module are cut at
  every mark, each mark being told as its piece begins.
- eSpeak NG 1.52 loses a mark that follows a full stop and a blank.
  `languages::ssml` puts a line end among the blanks before a mark, which does
  not change the sound.
- A setting that goes back to "not set" has no command in the protocol. Only a
  new connection brings the server's own value back.

## The synthesizers in Auri itself

`auri-espeak` and `auri-eloquence` make the sound without a speech server. No
library is linked into Auri: the workspace forbids unsafe code, and a crash or
an endless loop in a synthesizer must not take the screen reader with it.
Instead, each message is spoken by a small program that writes sound and
marks to its standard output. To stop the message, Auri kills the program. The
text goes to its standard input, never onto the command line, where other
users could read it.

- `auri-espeak-voice` uses eSpeak NG's library. `build.rs` compiles it where a
  C compiler and eSpeak NG's headers are present. Elsewhere Auri runs
  `espeak-ng` itself, which tells no marks, so messages are cut at them.
- `auri-eloquence-voice` is Eloquence itself, in Rust, with its languages in a
  folder of files. Auri offers Eloquence only where that folder is found. One
  program is always kept started for the next message with the language loaded,
  so the first sound comes a few milliseconds after it gets the text.

`auri-espeak/src/player.rs` plays both. It writes 10 ms at a time and drops
what the output still holds when speech is cancelled. `helper.rs` watches the
programs: one that writes nothing for four seconds is killed, and after three
messages in a row that came to nothing the synthesizer counts as broken.

Rate, pitch and volume go from -100 to 100, as in Speech Dispatcher.
`auri-espeak` converts them as Speech Dispatcher's eSpeak NG module does, so a
voice sounds the same whichever way it is reached.

### Eloquence

`auri-eloquence-engine` is a translation of the C source of
[OpenEVV](https://github.com/Mudb0y/openevv), which wrote IBM's Embedded
ViaVoice again, into safe Rust. Its functions have the names and the order of
the C functions, and each names the one it comes from. Read them side by side,
and do not tidy them: an oddity may be part of how a voice sounds. Many of its
files are longer than ours are, because the original's are.

What a language is, its rules, dictionaries and voices, is data that the engine
loads. `eloquence/build.sh` makes it from OpenEVV's source, at two commits named
in `eloquence/packs.py`, and writes a file for each language into
`target/eloquence`, with the tables of the synthesizer beside them. It compares
them with `eloquence/SHA256SUMS`. The folder also has what Auri changes in US
English, in `us-english/`: rules for ü, ö and ç, in OpenEVV's own notation, and
a list of names that the letter rules read better than the dictionary does.

After a change there, listen, then run `eloquence/build.sh --sums`.

The data belongs to IBM and ETI and is not under Auri's license. That is why the
repository has only what builds it. Release archives and packages do contain
it: the release workflow builds it in a job of its own.

Text reaches the engine through `auri-eloquence/src/text.rs`: it writes the text
in the character set of the language, and changes a few spellings the engine
reads badly.

Eloquence has no Turkish. Auri 1.2.0 and 1.3.0 had one, made from the Finnish
module and from rules that turned Turkish text into sounds. It was taken out
because it spoke badly and slowly.

The rules of a language give some texts up or break at them, as they do in the C
source and did in IBM's engine: "1=0,76" in English, the date 1/5/76 in Canadian
French, and thousands of misspelt words. What was not spoken by then would be
lost. So `auri-eloquence-voice` hands a message over sentence by sentence, each
with an index of its own before it, which changes nothing in the sound. When the
engine fails, `speaker.rs` starts another one at the sentence it had come to. That
sentence is read with its letters, digits and signs apart. If it fails again, its
words are read one by one, and the one at fault is spelled. The program ends with
an error only when even that is not spoken.

## Choosing a synthesizer and falling back

`Live` in `crates/auri/src/backend.rs` is the backend the queue owns. It holds
one engine and changes it between utterances when `speech.synthesizer`
changes. As in NVDA, a synthesizer that fails must not silence the user:

- At start, the synthesizer that is set is tried first, then the speech
  server, then eSpeak NG. Auri ends only when none of them can speak.
- A synthesizer that cannot start leaves the current one speaking, which says
  so. It is not tried again for a minute, because starting the speech server
  can take seconds of silence.
- A built-in synthesizer that turns out to be broken is replaced at the next
  utterance.

`Speaks` tells the rest of Auri what speaks now. That can differ from the
setting, so code that lists voices or shows voice settings must ask `Speaks`
and not the configuration. Each synthesizer keeps voice settings of its own
(`speech.kept_espeak` and its siblings), and one that stands in for another
speaks by its own (`SpeechSettings::for_synthesizer`).

## Changing the language

With automatic language switching on, a stretch in another language is spoken
by a voice for it. `languages::voice_for` chooses: the voice that is set when
it speaks the language, otherwise a voice of that dialect, then of that
language. A different dialect of the same language counts only with dialect
switching on. Words without a letter or digit stay in the voice before them,
so that a comma does not change the voice.

## Pronunciation

`Pronouncer::process` does what NVDA's `processText` does, in the same order:

1. The dictionaries: those of add-ons, the temporary one, the dictionary of
   the application that has the focus, the voice's, the default one, and the
   built-in one. The application dictionary is Auri's own idea.
2. The symbols, at the symbol level in force.
3. Line breaks become spaces.
4. Unicode normalization to NFKC, when it is on.

The crate reads and writes no file. The user's files lie beside the
configuration file and are read by `crates/auri/src/pronounce.rs`.

Dictionary entries and complex symbols are regular expressions written for
Python. `processor.rs` and `dictionary.rs` translate the differences, for
example that Python treats `i`, `I`, `ı` and `İ` as equal when case does not
count. Only the complex symbols form one large pattern. The thousands of
simple ones are looked up in a table, because one pattern for all of them took
about 12 MB for each language.

### Where the data comes from

`crates/auri-pronounce/data/locale/<locale>` holds up to three files for each
language, in NVDA's structure and named as NVDA names the language:

- `symbols.dic` and `characterDescriptions.dic` are NVDA's, unchanged. Do not
  edit them: copy newer ones from NVDA instead.
- `cldr.dic` holds the names of emoji and other characters from the Unicode
  CLDR. `scripts/cldr-symbols.py` makes these files from a CLDR release.

`data/symbols-en-auri.dic` is Auri's own: English names for symbols that NVDA
names only in Turkish. `build.rs` compresses all of it into the program, and a
language is unpacked when it is first spoken. A new file in the right folder
is enough to add a language. The licences are in `data/README`.

A symbol's name is looked up in the user's file, the language's symbols, its
CLDR names, English symbols and English CLDR names, in that order. The
language is that of the voice, or Auri's own when
`speech.trust_voice_language` is off.

### Capitals and spelling

`spelling.rs` in `auri-pronounce` names each character that is said by itself,
whatever the symbol level. A capital is told only there, never in running
text, by a change of pitch, the word "cap" or a beep. The synthesizer is
always told not to announce capitals, or the user would hear them twice.
Turkish pairs `i` with `İ` and `ı` with `I`; use the functions of these crates
rather than Rust's own case conversion.

## Sounds

`auri-sound` makes every sound in code (`tones.rs`); no recording is shipped.
A `Cue` names a sound. `Sounds::play` returns at once: a thread of its own
keeps the output open, and a new cue replaces the one that is playing.

`play` returns false when the sound cannot be heard, and the caller then says
the cue in words. A mode change must never be silent, so a new cue needs words
of its own unless silence is acceptable, as it is for the beep of a trapped
key.

The output is ALSA's default device, which on a desktop is PipeWire or
PulseAudio. `choose_output` selects one of PipeWire's outputs by name for the
sounds and for the built-in synthesizers. Speech Dispatcher plays through an
output of its own.

## Audio ducking

`crates/auri/src/ducking.rs` lowers the streams of other programs to a fifth
of their loudness while Auri speaks and for a second after, or for as long as
it runs. It follows the queue's `speaking_changes`, so a sound alone lowers
nothing. The sound server is reached through `pactl` (`ducking_pactl.rs`).

The difficult part is giving the volumes back. What is lowered is written to
`$XDG_RUNTIME_DIR/auri/ducked.json`, so that the next run can restore it after
a crash. A volume the user changed meanwhile is left alone. And since the
sound server remembers a program's last volume for its next stream, a stream
that ended while lowered would make that program quiet for good; Auri
remembers such programs and corrects their next stream. Streams that speak,
and short event sounds, are never lowered.

## Tests

Tests make no sound. Unit tests use `RecordingBackend`, `Sounds::silent` or an
output held in memory, and a run with `--speech recording` plays nothing. In
the isolated test session, `AURI_ESPEAK_OUTPUT` names a file that receives the
sound of the built-in synthesizers. The queue is tested with a paused clock in
`crates/auri-speech/tests/behavior/queue.rs`. A recording backend finishes far
sooner than a real voice, so give utterances a length to test a race. Tests of
Eloquence itself run only where its languages were built.
`auri speech-test` and `auri sound-test` play through the real output.
