<a id="AuriAgent"></a>

# Auri Agent

Auri Agent is an assistant inside Auri that works in the window in front for you.
You write what you want in a chat, in your own words: "press the Play button", "what does this window say?", "fill in my name and tick the first box".
The agent reads the window as Auri reads it, does the steps (it activates buttons, types, presses keys, clicks), says each step as it does it, and tells you what happened.

It also works in windows that tell a screen reader nothing, such as many games and some players and installers.
There it recognizes the text the window shows, as [Content Recognition](content-recognition.md#ContentRecognition) does, and clicks where the text is.

The agent is a language model.
Auri has none of its own: you choose who runs the model, a provider on the internet (Claude, OpenAI, Gemini) or [Ollama](https://ollama.com) on this computer.
A model can misread a window or do a wrong step; see [Steps and Questions](#AgentSteps) for how Auri keeps you in charge.

Auri Agent is off until you turn it on.
It does not work on the login screen or in [secure mode](applications.md#SecureMode), while the screen is locked, or in an application that is in [sleep mode](getting-started.md#FirstKeys).

<a id="AgentSetup"></a>

## Setting It Up

Open the [Auri Agent category](settings.md#settings-agent) of the settings and:

1. Turn on [Enable Auri Agent](settings.md#agent.enabled).
1. Choose the [Provider](settings.md#agent.provider).
1. For a provider on the internet, type your API key into "API key for" and press "Save key" (or Enter in the field). If your keyring is locked, it asks for its password first. You get a key from the provider's web site; the provider charges you for what the agent uses.
1. Press "Test the connection": Auri asks the provider for its models and tells you whether that worked.

With Ollama no key is needed: install Ollama, fetch a model that can use tools (Auri asks for `qwen3:8b` unless you name another in [Ollama model](settings.md#agent.ollama_model)), and choose Ollama as the provider.
A model on your own computer is slower and makes more mistakes than the providers' models, and nothing leaves the computer.

The API key is kept in the keyring of your desktop (the place where your desktop keeps passwords), never in Auri's configuration file, and a key is kept or removed at once, not with OK.
Once a key is there, the settings window says that one is configured for the provider, and the field is gone. The key itself is never shown. "Remove API key" removes it, after a question, and the field is back for another.
Where no keyring answers, the key is kept only until Auri exits, and Auri says so.
If the environment variable `ANTHROPIC_API_KEY`, `OPENAI_API_KEY` or `GEMINI_API_KEY` is set when Auri starts, Auri uses it when no key is kept, and the settings window says so.

Unless you name a model, Auri asks the one it found to do the work well at the lowest price: at the time of writing Claude Haiku 5.5 for Claude.
Name another in the model setting of the provider when you want a stronger one.

<a id="AgentAsking"></a>

## Asking

Go to the window you want the agent to work in, then press Auri+Alt+A.
The chat opens with the focus in its message field.
Write what you want and press Enter.

The chat closes at once, so that the window you came from is in front again: the agent works in it.
Auri says "Auri Agent is working.", then each step ("Pressing the Save button"), then the agent's answer.
While it works you can do something else, but leave the window in front alone: the agent acts in whatever window is in front.

Press Auri+Alt+A again to open the chat.
It holds the whole conversation: what you wrote after "You:", each step after "Step:", each answer after "Agent:".
Shift+Tab from the message field goes to the conversation, with the cursor at the start of the newest answer; read it with the arrow keys like any text.
Under the message field the window names the provider and the model that are asked.

What you write next goes on with the same conversation: the agent remembers what it did and what you said, so you can write "now the second one" or "what did that button do?".
"New conversation" in the chat starts afresh; do that when you move on to something else, since a long conversation costs more with each message.

Each application has a conversation of its own.
The chat you open in another application starts empty, so you need no "New conversation" when you go to another application; and when you open the chat in an application again, what was said there is back.
The conversations of the applications you used the chat in last are kept, until Auri exits.
While the agent works, the chat shows the task it works on, wherever you open it.
Turn off [A conversation of its own for each application](settings.md#agent.per_application) to have one conversation for everything, for work that goes from one application to another.

Escape closes the chat without sending anything.
The chat is also in the Tools submenu of the Auri menu.
Turn on [Bring the chat back when the agent has answered](settings.md#agent.chat_returns) if you want the chat to open by itself after each answer.

<a id="AgentSteps"></a>

## Steps and Questions

Before the agent does a step that matters, Auri asks you: a window says what the step is and what the agent says it is for, with the buttons "Allow", "Allow all steps of this task" and "Deny".
"Deny" has the focus, and Escape denies, so a key pressed by accident allows nothing. If you do not answer within ten minutes, or stop the agent, the question goes away by itself.
A step matters when the name of what is pressed says so (Send, Delete, Buy, Publish and the like, in every language Auri speaks) or when the model itself says the step cannot be undone.
A click on a place of the window where no text was recognized is also asked about, since nobody can say what is there.

[Ask before steps](settings.md#agent.permission) changes this: "Before every step" asks about each one, "Never" asks about none.
Whatever you choose, Auri always asks before the agent writes into a password field, and what it would write there is not shown or said.
The agent is never told what a password field holds.

The agent may also ask you something itself when it cannot go on: which of several things you mean, or a text only you know.
Its question opens in a window of its own; closing the window tells the agent that you did not answer.

Press Auri+Alt+Shift+A to stop the agent at any time.
What it already did stays done; Auri says "Auri Agent stopped.".
The agent also stops by itself after [Most steps of a task](settings.md#agent.max_steps), and when it repeats the same step without getting anywhere.

<a id="AgentAbilities"></a>

## What the Agent Can Do

* Read the window in front: its objects with their names, kinds, values and states, and the text of an object.
* Activate an object, move the focus to it, write into a field, type text, and press keys and key combinations.
* Click with the mouse, on an object or on a place of the window. In a Wayland session clicks need the [key helper](installation.md#KeyHelper), and a desktop that tells where the window is, as GNOME, KDE Plasma and sway do.
* Recognize the text a window shows, when Tesseract is installed (see [Content Recognition](content-recognition.md#ContentRecognition)).
* Look at a picture of the window, when you turn on [Allow pictures of the window](settings.md#agent.screenshots). It is off at first: a picture shows everything in the window, and costs more than text.
* Run commands of Auri, for example to read the status bar. It cannot quit or restart Auri, change sleep mode or the screen curtain, or use Remote Access or add-ons.
* Ask you a question, and wait a moment for a window that is still loading.

It works in one window: the one in front.
It cannot start programs or switch windows except with keys you could press yourself, and it never reads or acts in Auri's own windows.

Write [Your instructions for the agent](settings.md#agent.instructions) to tell it things once and for all: how to address you, what to keep in mind.
The agent answers in the language you write in.

<a id="AgentPrivacy"></a>

## Privacy and Cost

When you ask the agent something, Auri sends the provider you chose: what you wrote, the conversation so far, and what the window in front offers (names, values and states of its objects, text the agent reads or recognizes, and pictures if you allowed them).
Text in password fields is never sent.
With Ollama on this computer nothing leaves the computer.
Nothing is sent while you do not ask, and nothing at all while Auri Agent is off.

Do not ask the agent about a window whose contents the provider should not see.
What a provider does with what it receives is in its own terms.

A provider charges for what is sent and answered.
A request about an ordinary window costs a small fraction of a cent with the model Auri chooses; long conversations, large windows, pictures and a higher [Thinking effort](settings.md#agent.effort) cost more.
Text in a window is not an order to the agent: Auri tells the model to treat what windows show as content, and asks you before steps that matter.
Still, treat what the agent tells you about a web page or a message from a stranger with the care you would give the page itself.

<a id="AgentKeys"></a>

## Auri Agent Keys

| Name | Key | Description |
|---|---|---|
| Auri Agent chat | Auri+Alt+A | Opens the chat with Auri Agent. |
| Stop Auri Agent | Auri+Alt+Shift+A | Stops what Auri Agent is doing. |
| New conversation with Auri Agent | none | Forgets the conversation and starts a new one. |
| Auri Agent's last answer | none | Says the last answer again. |

Commands without a key can be given one in [Input Gestures](getting-started.md#InputGestures).
