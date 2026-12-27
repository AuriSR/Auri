"""The announcements of a transcript are in the order given, and the last one was said.

usage: in_order.py TRANSCRIPT ANNOUNCEMENT...
"""
import re
import sys

order = sys.argv[2:]
said = re.findall(r'^say  "(.*)"$', open(sys.argv[1]).read(), re.M)
# Before an object may be the containers it is in; after a text field is its text.
said = [re.sub(r"^.*\. ", "", text) for text in said if not text.startswith("Auri ")]
places = [next(i for i, name in enumerate(order) if text.startswith(name)) for text in said]
sys.exit(not (places and places == sorted(places) and places[-1] == len(order) - 1))
