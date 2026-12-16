"""End-to-end: every sample statement parses with the right parser and adds up."""

import pytest

from wellstub_parsers.registry import build_registry
from wellstub_parsers.source import SourceDocument


@pytest.fixture(scope="module")
def registry():
    return build_registry(use_entry_points=False)


def parse(registry, path):
    return registry.parse(SourceDocument(path))


def test_prairie_block_layout(registry, samples):
    files = sorted((samples / "prairie-example-operating").glob("*.pdf"))
    assert len(files) == 21
    out = parse(registry, files[0])
    assert out.parser.id == "prairie-example-operating"
    (st,) = out.documents
    assert st.operator_name == "Prairie Example Operating LLC"
    assert st.owner_no == "004512"
    assert st.check_no == "88101"
    assert st.check_date == "2025-03-20"
    assert len(st.lines) == 4
    assert round(sum(ln.owner_net for ln in st.lines), 2) == st.check_amount
    oil = st.lines[0]
    assert (oil.property_no, oil.well_name, oil.county, oil.state) == (
        "100234",
        "NORDBY 14-22H",
        "MCKENZIE",
        "ND",
    )
    assert oil.decimal == pytest.approx(0.00390625)
    assert {c.category for c in oil.charges} == {"severance", "extraction", "transportation"}


def test_prairie_missing_month_and_short_check(registry, samples):
    folder = samples / "prairie-example-operating"
    st = parse(registry, folder / "2026-01_check-88111.pdf").documents[0]
    assert {ln.well_name for ln in st.lines} == {"NORDBY 14-22H"}
    st = parse(registry, folder / "2026-04_check-88114.pdf").documents[0]
    assert round(sum(ln.owner_net for ln in st.lines) - st.check_amount, 2) == 12.40


def test_sample_butte_two_line_header(registry, samples):
    out = parse(registry, samples / "sample-butte-energy" / "2025-03_check-553201.pdf")
    assert out.parser.id == "generic-pdf-table"
    (st,) = out.documents
    assert st.operator_name == "SAMPLE BUTTE ENERGY INC."
    assert st.owner_name == "Nordby Family Minerals"
    assert st.owner_no == "NB-1182"
    assert len(st.lines) == 7
    assert round(sum(ln.owner_net for ln in st.lines), 2) == st.check_amount
    stripper = [ln for ln in st.lines if ln.well_name == "OLD BUTTE 1"]
    assert len(stripper) == 1
    assert 1.0 < stripper[0].owner_net < 1.3
    assert {ln.product for ln in st.lines} == {"oil", "gas", "ngl"}


def test_sample_butte_decimal_cut(registry, samples):
    st = parse(registry, samples / "sample-butte-energy" / "2025-11_check-553209.pdf").documents[0]
    decs = {ln.decimal for ln in st.lines if ln.well_name == "BUTTE STATE 3-16H"}
    assert decs == {0.00175781}


def test_demo_creek_csv(registry, samples):
    out = parse(registry, samples / "demo-creek-resources" / "check-detail-2025-2026.csv")
    assert out.parser.id == "generic-table"
    assert len(out.documents) == 21
    first, last = out.documents[0], out.documents[-1]
    for st in out.documents:
        assert round(sum(ln.owner_net for ln in st.lines), 2) == st.check_amount

    def share(st):
        return sum(ln.owner_deductions for ln in st.lines) / sum(ln.owner_gross for ln in st.lines)

    assert share(first) < 0.02
    assert share(last) > 0.35
    assert not any(c.category == "marketing" for ln in first.lines for c in ln.charges)
    assert any(c.category == "marketing" for ln in last.lines for c in ln.charges)


def test_1099_forms(registry, samples):
    forms = {}
    for f in sorted((samples / "tax-forms").glob("*.pdf")):
        out = parse(registry, f)
        assert out.parser.id == "form-1099-misc"
        (form,) = out.documents
        forms[form.payer_name] = form
    assert set(forms) == {
        "Prairie Example Operating LLC",
        "Sample Butte Energy, Inc.",
        "Demo Creek Resources",
    }
    demo = forms["Demo Creek Resources"]
    assert demo.tax_year == 2025
    assert demo.recipient_name == "Nordby Family Minerals"
    assert demo.payer_tin == "00-0000303"
    assert demo.federal_withheld == 0.0


def test_bank_deposits(registry, samples):
    out = parse(registry, samples / "bank" / "checking-deposits-2025-2026.csv")
    assert out.parser.id == "bank-deposits"
    (dl,) = out.documents
    assert len(dl.deposits) == 63
    by_check = {d.check_no: d for d in dl.deposits}
    assert by_check["88101"].payer == "PRAIRIE EXAMPLE OPER"
    assert by_check["553212"].amount > 0
