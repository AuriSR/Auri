#!/usr/bin/env python3
"""A stand-in for a model provider, speaking Ollama's API on a local port: it
answers each request of Auri Agent by rule, from what the request holds, so
that a scenario says the same every time and nothing leaves the computer.

  "start the game": recognize the window's text, click where "Start game" was
                    recognized, then answer.
  "save":           activate the button "Save" of the list of objects, then answer.
  "delete":         a step it marks as risky (Auri asks the user first), then
                    answers with what Auri said about it.
  anything else:    an answer without a step.

usage: agent_model.py <file to write the port to>
Test fixture only.
"""
import json
import re
import sys
import time
from http.server import BaseHTTPRequestHandler, HTTPServer


def call(name, **arguments):
    return {"role": "assistant", "content": "", "tool_calls": [{"function": {"name": name, "arguments": arguments}}]}


def say(text):
    return {"role": "assistant", "content": text}


def answer(messages):
    at = max(i for i, m in enumerate(messages) if m["role"] == "user" and not m["content"].startswith("The picture"))
    asked = messages[at]["content"]
    request = asked.split("<screen>")[0].lower()
    results = [m for m in messages[at + 1:] if m["role"] == "tool"]
    last = results[-1] if results else None
    if "start the game" in request:
        if last is None:
            return call("recognize_text")
        if last.get("tool_name") == "recognize_text":
            found = re.search(r'"Start game" at x (\d+), y (\d+)', last["content"])
            if not found:
                return say("I could not find Start game in the window.")
            return call("click", x=int(found.group(1)), y=int(found.group(2)), note="Clicking Start game")
        title = re.search(r'Window "([^"]*)"', last["content"])
        return say("I clicked Start game. The window is now called %s." % (title.group(1) if title else "something else"))
    if "save" in request or "delete" in request:
        name = "Save" if "save" in request else "Cancel"
        if last is None:
            found = re.search(r'^\s*(\d+) button "%s"' % name, asked, re.M)
            if not found:
                return say("There is no %s button in this window." % name)
            if name == "Save":
                return call("activate", object=int(found.group(1)), note="Pressing Save")
            return call("activate", object=int(found.group(1)), note="Deleting everything", risky=True)
        if name == "Save":
            return say("I pressed Save. The status line says %s." % ("Saved" if '"Saved"' in last["content"] else "nothing new"))
        return say("Done." if "Activated" in last["content"] else "I did not do it: you did not allow the step.")
    return say("You asked: %s" % asked.split("\n")[0].strip())


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def reply(self, body):
        data = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        self.reply({"models": [{"name": "stand-in"}]})

    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))))
        # A provider takes a moment: what Auri says about the window is said before the answer.
        time.sleep(0.5)
        self.reply({"model": asked.get("model"), "message": answer(asked["messages"]), "done": True, "done_reason": "stop", "prompt_eval_count": 1, "eval_count": 1})


server = HTTPServer(("127.0.0.1", 0), Handler)
with open(sys.argv[1], "w") as out:
    out.write(str(server.server_address[1]))
server.serve_forever()
