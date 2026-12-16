"""wellstub-parsers: turn royalty statements into one normalized ledger.

The package has three layers:

* :mod:`wellstub_parsers.schema` - the normalized records every parser emits.
* :mod:`wellstub_parsers.source` - a loaded input file (PDF text lines, CSV/XLSX rows).
* :mod:`wellstub_parsers.registry` - discovers parser plugins and picks the best one.

A parser plugin is any subclass of :class:`wellstub_parsers.base.Parser`.
See ``docs/writing-a-parser.md`` in the Wellstub repository.
"""

from wellstub_parsers.base import Parser, ParserInfo
from wellstub_parsers.schema import (
    SCHEMA_VERSION,
    Charge,
    Deposit,
    DepositList,
    Line,
    Statement,
    TaxForm,
)

__version__ = "1.0.0"

__all__ = [
    "SCHEMA_VERSION",
    "Charge",
    "Deposit",
    "DepositList",
    "Line",
    "Parser",
    "ParserInfo",
    "Statement",
    "TaxForm",
    "__version__",
]
