from collections.abc import Sequence
from typing import Final, Literal, final

__all__ = [
    "Conflict",
    "Edit",
    "Element",
    "EndSurvey",
    "Error",
    "Feeder",
    "Hop",
    "InferenceScore",
    "Isolation",
    "Loop",
    "MemoryStore",
    "Nearest",
    "Network",
    "Question",
    "__version__",
]

_Point = tuple[float, float]
_End = Literal["start", "end"]
_Contact = tuple[_End, _End]
__version__: str

class Error(ValueError): ...

class Conflict(Error):
    ids: list[str]

@final
class Element:
    id: Final[str]
    kind: Final[str]
    role: Final[str]
    open: Final[bool]
    weight: Final[int]
    points: Final[list[_Point]]
    length: Final[float | None]
    feeder: Final[str | None]
    is_recorded_only: Final[bool]
    def recorded_only(self) -> Element: ...
    def with_feeder(self, label: str) -> Element: ...
    @staticmethod
    def point(
        id: str,
        role: Literal["source", "device", "consumer", "container"],
        kind: str,
        at: _Point,
        *,
        open: bool = False,
        weight: int = 1,
    ) -> Element: ...
    @staticmethod
    def line(
        id: str, kind: str, points: list[_Point], *, length: float | None = None, open: bool = False
    ) -> Element: ...
    @staticmethod
    def container(id: str, kind: str, points: list[_Point]) -> Element: ...

@final
class Loop:
    elements: Final[list[str]]

@final
class Hop:
    field: Final[str | None]
    origin: Final[str]
    target: Final[str]
    basis: Final[Literal["recorded", "inferred", "unknown"]]
    evidence: Final[
        Literal["named", "touch", "on-line", "near-object", "near-line", "unknown"] | None
    ]
    metres: Final[float | None]
    by: Final[str | None]

@final
class Isolation:
    outcome: Final[Literal["already-unfed", "unblocked", "isolated"]]
    boundary: Final[list[str]]
    consumers: Final[list[str]]
    weight: Final[int | None]
    path: Final[list[Hop]]

@final
class Nearest:
    id: Final[str]
    kind: Final[str]
    near: Final[str]
    metres: Final[float]

@final
class EndSurvey:
    line: Final[str]
    end: Final[str]
    at: Final[_Point]
    nearest: Final[list[Nearest]]

@final
class Question:
    key: Final[str]
    end: Final[Literal["start", "end"] | None]
    reason: Final[str | None]
    total: Final[int | None]
    candidates: Final[list[Nearest]]
    impact_complete: Final[bool]
    labels: Final[list[tuple[str, int]]]
    recorded: Final[float | None]
    ends: Final[float | None]
    def render(self, language: Literal["en", "de"] = "en") -> str: ...
    at: Final[_Point | None]
    id: Final[str]
    message: Final[str]
    elements: Final[list[str]]
    consumers: Final[int]

@final
class Feeder:
    id: Final[str]
    sources: Final[list[str]]
    elements: Final[list[str]]
    open_points: Final[list[str]]
    questions: Final[list[str]]
    complete: Final[bool]

@final
class InferenceScore:
    tp: Final[int]
    fp: Final[int]
    missed: Final[int]
    unknown: Final[int]
    negatives: Final[int]
    loose: Final[int]
    ambiguous: Final[int]
    ends: Final[int]
    recorded: Final[int]
    excluded: Final[int]
    precision: Final[float | None]
    recall: Final[float | None]
    judged: Final[float | None]

@final
class Network:
    def score(
        self,
        positive: list[tuple[str, str]],
        negative: list[tuple[str, str]],
        *,
        ends: list[tuple[str, Literal["start", "end"]]] | None = None,
    ) -> InferenceScore: ...
    def __init__(self) -> None: ...
    def __len__(self) -> int: ...
    def add(self, element: Element) -> None: ...
    def element(self, id: str) -> Element | None: ...
    def link(self, a: str, b: str, *, by: str | None = None) -> None: ...
    def link_ends(
        self, a: str, b: str, ends: Sequence[_Contact], *, by: str | None = None
    ) -> None: ...
    def end_contacts(self, a: str, b: str) -> list[_Contact]: ...
    def named_targets(self, line: str, end: Literal["start", "end"]) -> list[tuple[str, str]]: ...
    def clear_names(self, line: str, end: Literal["start", "end"]) -> int: ...
    def name_end(
        self, line: str, end: Literal["start", "end"], target: str, field: str
    ) -> None: ...
    def place(self, inner: str, outer: str) -> None: ...
    def separate(self, a: str, b: str) -> None: ...
    def accept(self, question: str) -> None: ...
    def reopen(self, question: str) -> bool: ...
    def set_open(self, id: str, open: bool) -> None: ...
    def set_reach(
        self,
        objects: dict[str, float] | None = None,
        *,
        lines: float | None = None,
        sites: float | None = None,
        through: list[str] | None = None,
    ) -> None: ...
    def ids(self) -> list[str]: ...
    def survey(self, metres: float) -> list[EndSurvey]: ...
    def sites(self) -> list[list[str]]: ...
    def within(self, inner: str) -> list[str]: ...
    def contents(self, outer: str) -> list[str]: ...
    def accepted(self) -> list[str]: ...
    def separations(self) -> list[tuple[str, str]]: ...
    def neighbours(self, id: str) -> list[Hop]: ...
    def review(
        self, saved: Question
    ) -> Literal["unchanged", "changed", "incomplete", "absent"]: ...
    def connection_count(self) -> int: ...
    def record_edits(self) -> list[Edit]: ...
    def connections(self, *, offset: int = 0, limit: int | None = None) -> list[Hop]: ...
    def basis(self, a: str, b: str) -> Hop | None: ...
    def path(self, a: str, b: str) -> list[str] | None: ...
    def path_with_basis(self, a: str, b: str) -> list[Hop] | None: ...
    def isolation(self, target: str, controls: Sequence[str]) -> Isolation: ...
    def loops(self) -> list[Loop]: ...
    def bypassed_open_points(self) -> list[str]: ...
    def path_to_source_with_basis(self, id: str) -> list[Hop] | None: ...
    def path_to_source(self, id: str) -> list[str] | None: ...
    def sources_of(self, id: str) -> list[str]: ...
    def elements_behind(self, id: str) -> list[str]: ...
    def consumers_behind(self, id: str) -> list[str]: ...
    def count_behind(self, id: str) -> int: ...
    def check(self, limit: int | None = None, *, offset: int = 0) -> list[Question]: ...
    def feeders(self) -> list[Feeder]: ...
    def schematic(self, movable: list[str]) -> dict[str, _Point]: ...

@final
class Edit:
    @staticmethod
    def put(element: Element) -> Edit: ...
    @staticmethod
    def remove(id: str) -> Edit: ...
    @staticmethod
    def name_end(line: str, end: Literal["start", "end"], target: str, field: str) -> Edit: ...
    @staticmethod
    def clear_names(line: str, end: Literal["start", "end"]) -> Edit: ...
    @staticmethod
    def link(a: str, b: str, *, by: str | None = None) -> Edit: ...
    @staticmethod
    def link_ends(a: str, b: str, ends: Sequence[_Contact], *, by: str | None = None) -> Edit: ...
    @staticmethod
    def unlink(a: str, b: str) -> Edit: ...

@final
class MemoryStore:
    def __init__(self) -> None: ...
    @property
    def head(self) -> int: ...
    def apply(self, edits: list[Edit], effective_day: int, base: int) -> int: ...
    def at(self, day: int, known: int | None = None) -> Network: ...
