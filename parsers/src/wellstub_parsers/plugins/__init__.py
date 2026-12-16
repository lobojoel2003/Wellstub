"""Parsers that ship with wellstub-parsers."""

from wellstub_parsers.plugins.deposits import BankDepositsParser
from wellstub_parsers.plugins.form_1099 import Form1099Parser
from wellstub_parsers.plugins.generic_pdf import GenericPdfTableParser
from wellstub_parsers.plugins.generic_table import GenericTableParser
from wellstub_parsers.plugins.prairie_example import PrairieExampleParser

BUILTIN_PARSERS = (
    GenericTableParser,
    GenericPdfTableParser,
    Form1099Parser,
    BankDepositsParser,
    PrairieExampleParser,
)

__all__ = [
    "BUILTIN_PARSERS",
    "BankDepositsParser",
    "Form1099Parser",
    "GenericPdfTableParser",
    "GenericTableParser",
    "PrairieExampleParser",
]
