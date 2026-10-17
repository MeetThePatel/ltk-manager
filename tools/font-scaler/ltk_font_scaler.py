from __future__ import annotations

import argparse
import sys
from pathlib import Path

from fontTools.ttLib import TTFont, TTLibError

MIN_SIZE_PERCENT = 50
MAX_SIZE_PERCENT = 150
MIN_UNITS_PER_EM = 16
MAX_UNITS_PER_EM = 16384


def scaled_units_per_em(units_per_em: int, size_percent: int) -> int:
    if not MIN_SIZE_PERCENT <= size_percent <= MAX_SIZE_PERCENT:
        raise ValueError(
            f"size-percent must be between {MIN_SIZE_PERCENT} and {MAX_SIZE_PERCENT}"
        )

    next_units = round(units_per_em * 100 / size_percent)
    if not MIN_UNITS_PER_EM <= next_units <= MAX_UNITS_PER_EM:
        raise ValueError(
            "requested size would produce an unsupported units-per-em value "
            f"({next_units})"
        )
    return next_units


def scale_font(input_path: Path, output_path: Path, size_percent: int, face_index: int) -> None:
    font = TTFont(
        str(input_path),
        fontNumber=face_index,
        recalcBBoxes=False,
        recalcTimestamp=False,
    )

    try:
        head = font["head"]
        head.unitsPerEm = scaled_units_per_em(head.unitsPerEm, size_percent)
        output_path.parent.mkdir(parents=True, exist_ok=True)
        font.save(str(output_path), reorderTables=False)
    finally:
        font.close()


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="ltk-font-scaler",
        description="Generate a derived TTF/OTF with adjusted effective font size.",
    )
    parser.add_argument("--input", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--size-percent", required=True, type=int)
    parser.add_argument("--face-index", type=int, default=0)
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)

    try:
        scale_font(args.input, args.output, args.size_percent, args.face_index)
    except (OSError, TTLibError, ValueError, KeyError) as exc:
        print(f"font scaling failed: {exc}", file=sys.stderr)
        return 1

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
