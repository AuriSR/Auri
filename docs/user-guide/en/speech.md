<a id="Speech"></a>

# Speech

This chapter is about how Auri speaks: the synthesizer and voice, the settings you can change while working, symbols and dictionaries, and the speech viewer. The settings are in the [Speech](settings.md#settings-speech) category of the settings window; press Auri+Control+V to open it.

<a id="Synthesizers"></a>

## Synthesizers

The setting [Synthesizer](settings.md#speech.synthesizer) chooses what speaks:

* Speech Dispatcher, the default: the speech server of the Linux desktop. It speaks through one of its output modules, such as eSpeak NG. You can choose the module with [Output module](settings.md#speech.module); Default lets the speech server choose.
* eSpeak NG: Auri speaks with eSpeak NG itself, without a speech server, as NVDA does with the eSpeak NG it includes. It starts quickly and reports exactly where speech is, so say all follows the speech closely.
* [Eloquence](#Eloquence): the voices many screen reader users know, in ten languages, also without a speech server. It answers a key almost at once.

Each synthesizer keeps its own voice, variant, rate, rate boost, pitch, inflection and volume: when you go back to one, it speaks as you left it. The first time you choose Speech Dispatcher or eSpeak NG, it takes over the voice settings of the other, because both have eSpeak NG's voices under the same names. Eloquence starts with its own defaults.

<a id="Eloquence"></a>

## Eloquence

Eloquence comes with Auri, and there is nothing to set up: press Auri+Control+S and choose Eloquence.

The [Voice](settings.md#speech.voice) is the language: US and British English, Castilian and Latin American Spanish, French, Canadian French, German, Italian, Brazilian Portuguese and Finnish. The [Variant](settings.md#speech.variant) is the speaker: Reed, Shelley, Bobby, Rocko, Glen, Sandy, Grandma or Grandpa. With no voice chosen, Reed speaks Auri's language if Eloquence has it, else US English. With automatic language switching, the same speaker speaks the other languages.

Eloquence does not speak Turkish. The English voices read ç, ö and ü in Turkish words as near to Turkish as English comes.

If you built Auri yourself and Eloquence is not listed, its languages were not built: run `eloquence/build.sh` in the source folder. Auri looks for them beside its programs and in `~/.local/share/auri/eloquence`.

The Speech settings have more while Eloquence is the synthesizer:

* [Head size](settings.md#speech.head_size), [Roughness](settings.md#speech.roughness) and [Breathiness](settings.md#speech.breathiness): how the voice sounds, from -100 to 100. 0 leaves the voice as it is.
* [Expand abbreviations](settings.md#speech.expand_abbreviations): speaks "Dr." as "doctor". Off by default.
* [Phrase prediction](settings.md#speech.phrase_prediction): pauses between the phrases of a long sentence. Off by default.
* [Shorten pauses](settings.md#speech.shorten_pauses): Never, At end of text only (the default) or Always, which shortens the pauses at punctuation marks too.
* [Allow backquote voice tags](settings.md#speech.voice_tags): obeys Eloquence's own commands in a text, such as `` `vs80 ``, which changes the speed. Off by default, because any text could then change how Auri speaks.
* [Sample rate](settings.md#speech.sample_rate): 11.025 kHz, the default, is that of Eloquence. The voices sound the same at a higher one.

You can use Eloquence's own dictionaries. Put them into the folder `dictionaries/eloquence` beside Auri's configuration file, by the names Eloquence's users give them: `enumain.dic` for whole words, `enuroot.dic` for the roots of words and `enuabbr.dic` for abbreviations of US English. Other languages begin with `eng` (British English), `esp`, `esm`, `fra`, `frc`, `deu`, `ita`, `ptb` and `fin`. A changed file is used from the next words on. Auri's own [speech dictionaries](#SpeechDictionaries) work with Eloquence as with every synthesizer.

<a id="SelectSynthesizer"></a>

## Choosing a Synthesizer

Press Auri+Control+S anywhere to open the Select Synthesizer dialog. The Change... button beside the synthesizer in the [Speech settings](settings.md#settings-speech) opens it too. The dialog has:

* Synthesizer: the synthesizers of this computer. The focus is here; choose one with the Up and Down arrows.
* Output module: with Speech Dispatcher only, the module it speaks through.
* [Audio output device](settings.md#speech.output_device): the output that Auri's own synthesizers and Auri's sounds are played through, for example your headphones. Default is the output the desktop uses. Speech Dispatcher uses its own output.
* [Audio ducking mode](settings.md#speech.audio_ducking): whether other programs are made quieter while Auri speaks.
* OK, or Enter, changes to the synthesizer at once: Auri speaks with it as the dialog closes. Cancel, or Escape, changes nothing.

If the synthesizer cannot be loaded, the one before speaks on, Auri says for example "Could not load the eSpeak NG synthesizer." in a message, and nothing is changed. Press Enter to close the message; the dialog stays open, so you can choose another.

<a id="VoiceSettings"></a>

## Voice and Speech Settings

These settings change the voice:

* [Voice](settings.md#speech.voice): one of the voices of the synthesizer. Default lets the speech server choose a voice for the language.
* [Variant](settings.md#speech.variant): where the synthesizer has variants of its voices, as eSpeak NG and Eloquence have, the variant to speak in. None speaks the voice as it is. A variant needs a voice to be chosen.
* [Language](settings.md#speech.language): the language to speak in, such as `en` or `tr`. Left empty, and with no voice chosen, Auri's own language is spoken; when that is English, the speech server chooses.
* [Rate](settings.md#speech.rate): how fast Auri speaks, from -100 (slowest) to 100 (fastest). The default is 0.
* [Rate boost](settings.md#speech.rate_boost): speech faster than the fastest rate, up to three times with eSpeak NG in Auri itself and 1.6 times with Eloquence. Off by default.
* [Pitch](settings.md#speech.pitch): from -100 (lowest) to 100 (highest). The default is 0.
* [Inflection](settings.md#speech.inflection): how much the pitch rises and falls as Auri speaks, from 0 (flat) to 100. The default is 75.
* [Volume](settings.md#speech.volume): from -100 (quietest) to 100 (loudest). The default is 100.

Rate boost and inflection are shown only while eSpeak NG or Eloquence is the synthesizer. Speech Dispatcher's output modules have no rate boost or inflection.

<a id="SpeechSettingsRing"></a>

## The Speech Settings Ring

To change the most common speech settings from anywhere, without opening the settings window, use the speech settings ring (NVDA's synth settings ring).

| Name | Key | Description |
|---|---|---|
| Next synth setting | Auri+Control+Right arrow (laptop: Auri+Shift+Control+Right arrow) | Moves to the next setting of the ring, and to the first after the last. |
| Previous synth setting | Auri+Control+Left arrow (laptop: Auri+Shift+Control+Left arrow) | Moves to the previous setting of the ring, and to the last before the first. |
| Increase synth setting | Auri+Control+Up arrow (laptop: Auri+Shift+Control+Up arrow) | Increases the setting you are on, or chooses the next voice. |
| Decrease synth setting | Auri+Control+Down arrow (laptop: Auri+Shift+Control+Down arrow) | Decreases the setting you are on, or chooses the previous voice. |
| Increase synth setting in a larger step | Auri+Control+Page up (laptop: Auri+Shift+Control+Page up) | Increases the setting in a larger step. |
| Decrease synth setting in a larger step | Auri+Control+Page down (laptop: Auri+Shift+Control+Page down) | Decreases the setting in a larger step. |

The ring holds, in this order:

* Voice, when the synthesizer lists its voices: Default first, then each voice by name;
* Variant, while the chosen voice has variants: None first, then each variant;
* Rate;
* Rate boost, with eSpeak NG in Auri itself or Eloquence: Up turns it on, Down turns it off;
* Pitch;
* Inflection, with eSpeak NG in Auri itself or Eloquence;
* Volume.

The ring starts at Rate. Each step is 10 on the scale of -100 to 100, and a larger step 40. A voice moves one at a time, or 20 at a time with the larger step; inflection moves by 5, or by 20. At either end a setting stops and says its value again.

Auri says the setting and its value, for example "Rate 40", already at the new rate. The change is saved at once, as if made in the settings window. If no setting is available, Auri says "No settings".

<a id="AutomaticLanguageSwitching"></a>

## Automatic Language Switching

With [Automatic language switching (when supported)](settings.md#speech.auto_language), on by default, the text of a web page in browse mode is spoken by a voice of the language the page marks it with. Auri's own words, such as roles and states, are spoken by the voice you chose. With [Automatic dialect switching (when supported)](settings.md#speech.auto_dialect), off by default, another dialect of the same language, such as American English for a British voice, gets a voice of its own too.

Some things to know:

* Switching needs a voice or a speech language to be chosen in the Speech settings.
* The language is taken for each block of a page, such as a paragraph. Words marked in another language inside a paragraph are spoken in the language of the paragraph.
* Text fields, the Auri Cursor and focus are not switched.
* If the synthesizer has no voice for a language, the text is spoken by your voice, and nothing is said about it.
* Chromium gives a page that names no language the language of its own menus, so such a page is read in that language. Turn automatic language switching off if this disturbs you.

<a id="SymbolLevel"></a>

## Punctuation and Symbols

Auri says punctuation and symbols itself, with NVDA's symbol files, which name them in more than sixty languages. The setting [Punctuation/symbol level](settings.md#speech.symbol_level) decides how many of them are spoken in a text: none, some (the default), most or all. Press Auri+P to go to the next level; Auri says, for example, "Symbol level most", and keeps the level. A character said by itself, as when you move by character, is always named.

| Name | Key | Description |
|---|---|---|
| Speech symbol level | Auri+P | Cycles through speech symbol levels which determine what symbols are spoken. |

[Trust voice's language when processing characters and symbols](settings.md#speech.trust_voice_language), on by default, has symbols and emoji said in the language of the voice you chose, whatever Auri's own language is and whatever [Language](settings.md#speech.language) says: with a Turkish voice, "virgül" and not "comma". Off, they are said in Auri's own language. What is not named in the voice's language is said in English.

[Extra dictionaries for character and symbol processing](settings.md#speech.symbol_dictionaries) has one entry, "Unicode Consortium data (including emoji)", on by default. With it, emoji and many other characters are said by the names the Unicode Consortium gives them, such as "grinning face". The command Report CLDR characters turns this on and off; it has no key, as in NVDA, but you can give it one in [Input Gestures](getting-started.md#InputGestures).

<a id="SymbolPronunciation"></a>

### Punctuation/Symbol Pronunciation

To change how a symbol is said, choose Punctuation/symbol pronunciation... in the Auri menu. The window's title names the language of the symbols, for example "Symbol Pronunciation (English)": with Trust voice's language on, these are the symbols of your voice's language.

The window has a filter field, the list of symbols with their replacements, levels and whether the symbol is preserved, and below it the fields of the chosen symbol: Replacement, Level and "Send actual symbol to synthesizer". Add adds a symbol of your own; Remove removes one you added. Your changes take effect when you press OK, and are saved as yours, beside your settings.

<a id="Spelling"></a>

## Characters Said by Themselves

When Auri says one character by itself, as when you move by character, type, or delete a character, and when it spells a text, it says each character as NVDA does. A punctuation mark or symbol is said by the name NVDA's symbol files give it, whatever the symbol level: "dot", "comma", "bang", "question", "semi", "tick", "space". If you changed the name of a symbol in [Punctuation/symbol pronunciation](#SymbolPronunciation), that name is said. A text that is spelled is said one character at a time, with a short pause after each.

<a id="CapitalLetters"></a>

## Capital Letters

A capital letter is told only where a character is said by itself or a text is spelled. In running text, capitals are not told. Three settings decide how, and they can be on together:

* [Capital pitch change percentage](settings.md#speech.capital_pitch_change): the pitch of the voice changes for a capital letter. The value goes from -100 to 100; a positive value raises the pitch, a negative value lowers it, and 0 leaves it as it is. The default is 30.
* [Say cap before capitals](settings.md#speech.say_cap_for_capitals): "cap" is said before a capital letter: "cap A". Off by default.
* [Beep for capitals](settings.md#speech.beep_for_capitals): a short beep is played for a capital letter. Off by default.

<a id="UnicodeNormalization"></a>

## Unicode Normalization

Some characters are another way of writing a letter or a digit: a ligature such as "ﬁ", a letter in a circle, a full-width letter, or a letter with its accent written after it as a character of its own. Many synthesizers cannot say them. With [Unicode normalization](settings.md#speech.unicode_normalization), on by default, Auri says such a character as the letters or digits it stands for: "ﬁne" is said as "fine".

When you move onto such a character, or it is spelled, Auri says what it stands for and then "normalized": "f i normalized". Turn [Report 'Normalized' when navigating by character](settings.md#speech.report_normalized_for_character_navigation) off to leave the word out.

A character that has a name of its own in the symbols, such as "²" (superscript 2), keeps that name.

<a id="DelayedCharacterDescriptions"></a>

## Delayed Character Descriptions

With [Delayed descriptions for characters on cursor movement](settings.md#speech.delayed_character_descriptions), off by default, Auri says the word that stands for a letter one second after you move onto it by character: you hear "b", and after a second "Bravo". The words are those of the language of your voice, which NVDA has for more than sixty languages; a letter without a word in it is said by the English one. In Chinese, Japanese and Korean they tell which character it is. This helps to tell letters apart that sound alike. The word is not said if you press another key or Auri says something else in that second. The command Delayed character descriptions turns this on and off; it has no key, as in NVDA, but you can give it one in [Input Gestures](getting-started.md#InputGestures).

<a id="SpeechDictionaries"></a>

## Speech Dictionaries

Speech dictionaries change how words and phrases are spoken. They work as NVDA's speech dictionaries, and their files have NVDA's format. Choose Speech dictionaries in the Auri menu; it has:

* Default dictionary...: its entries are used everywhere.
* Voice dictionary...: its entries are used only with the voice in use.
* Temporary dictionary...: its entries are used until Auri exits, and are never saved.
* Application dictionary...: its entries are used only while the application you were in before you opened the menu has the focus. NVDA has no such dictionary. Its entries are applied before those of the voice and default dictionaries.

Each dictionary window lists its entries, with the buttons Add, Edit, Remove (also the Delete key), Remove all, OK and Cancel. When you add or edit an entry, you fill in:

* Pattern: what is to be replaced. A pattern is required.
* Replacement: what is said instead.
* Comment: a note for yourself.
* Case sensitive: whether capitals must match.
* Type: Anywhere, Whole word, Part of word, Start of word, End of word, Regular expression, or Unix shell-style wildcards.

A mistake in a regular expression is reported before the entry is accepted. Your changes take effect when you press OK in the dictionary window, and are saved in the folder `dictionaries` beside your settings.

<a id="AudioDucking"></a>

## Audio Ducking

Audio ducking makes the sound of other programs quieter, so that Auri is heard over it. The setting [Audio ducking mode](settings.md#speech.audio_ducking) has three choices: No ducking (the default), Duck when outputting speech, and Always duck. Press Auri+Shift+D to go to the next one; Auri says it and keeps it.

| Name | Key | Description |
|---|---|---|
| Cycle audio ducking mode | Auri+Shift+D | Cycles through audio ducking modes which determine when Auri lowers the volume of other sounds. |

Audio ducking works where the sound server of the desktop understands the PulseAudio protocol, as PipeWire and PulseAudio do; elsewhere Auri says "Audio ducking not supported". Other programs get their own volume back when speech has ended, when you change the mode, and when Auri exits.

<a id="SpeechSayAll"></a>

## Say All

Say all reads from where you are to the end. Press Auri+Down arrow (laptop: Auri+A) in a text to read from the caret on. Any key stops it, and the caret stays at the line that was being read.

Say all reads as NVDA reads, without pauses at the ends of lines: a sentence that goes on to the next line is spoken as one sentence. As speech reaches each line, the caret moves to it, so when you stop say all you are where you stopped listening. Say all reads the same way in browse mode, with the Auri Cursor, and in a text recognized with OCR.

While say all reads, Auri keeps the screen from turning off or locking. This is the setting [Prevent display from turning off during say all or reading with braille](settings.md#general.keep_display_on) in the General settings, on by default.

<a id="WhatAuriSaid"></a>

## Going Back to What Auri Said

When you missed something, or want to keep it, you can go back through what Auri said, wherever you are:

* Shift+F11 goes back to the announcement before, and says it again. Press it again for the one before that.
* Shift+F12 goes forward again. At the first and the last announcement Auri beeps, and says that one again.
* F12 copies the announcement you are at to the clipboard, and beeps. If you have not gone back, that is the last thing Auri said.
* Auri+H shows everything in a window, the newest first, one announcement below the other. There you can read, select and copy it like any text. Escape closes the window.

As soon as Auri says something new, you are at the newest announcement again.

To copy several announcements together, press Auri+Shift+F11. Auri says "Started recording speech" and collects everything it says from then on. Auri+Shift+F12 ends that and copies all of it to the clipboard, an announcement on each line.

Auri keeps the last 500 announcements, and forgets them when it exits. You can change [how many it keeps](settings.md#speech.announcements_kept) in the Speech settings, and also [what tells you that something was copied](settings.md#speech.after_copying) and whether spaces at the [start](settings.md#speech.trim_start_when_copying) and the [end](settings.md#speech.trim_end_when_copying) are left out of it.

F12, Shift+F11 and Shift+F12 do not reach the application any more. If you need one of them there, press Auri+F2 first, which passes the next key on, or give the command another function key in [Input Gestures](getting-started.md#InputGestures). An application in sleep mode gets all of its keys. On the lock screen and the login screen, what Auri said cannot be gone through or copied.

<a id="SpeechViewer"></a>

## The Speech Viewer

The speech viewer is a window that shows, as text, what Auri says, one utterance on each line, as NVDA's speech viewer does. It helps sighted people working with you, and lets you read again what was said.

To turn it on and off, choose Tools and then Speech viewer in the Auri menu. The command Speech viewer does the same and says "speech viewer enabled" or "speech viewer disabled"; it has no key, as in NVDA, but you can give it one in [Input Gestures](getting-started.md#InputGestures). Closing the window also turns the viewer off.

The window, "Auri Speech Viewer", opens without taking the focus from the application you are in. Switch to it as to any other window; its check box has the focus then. The window has:

* the text of what was said, read-only, with the caret at its end;
* the check box "Show Speech Viewer on Startup", which has the viewer open each time Auri starts. It is also in the General settings: [Show Speech Viewer on Startup](settings.md#speech_viewer.show_at_startup).

While the text has the focus, or the mouse pointer is over it, nothing new is added, so that you can read it in peace; what is said meanwhile is not shown, as in NVDA.

The speech viewer is not available on the lock screen and on the login screen. Locking the session clears it.
