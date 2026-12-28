"""Fits Newton's law of cooling to the temperatures of a cup of tea."""

from math import log


# ANCHOR: fit
def fit(temperatures, room):
    """How fast a cup cools, from its temperature in each minute."""
    logs = [log(t - room) for t in temperatures]
    minutes = range(len(logs))
    middle = sum(minutes) / len(logs)
    average = sum(logs) / len(logs)
    top = sum((m - middle) * (y - average) for m, y in zip(minutes, logs))
    return -top / sum((m - middle) ** 2 for m in minutes)
# ANCHOR_END: fit
