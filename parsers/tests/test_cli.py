import json

import pytest

from wellstub_parsers.cli import main

PLUGIN = """
from wellstub_parsers import Parser, Statement, Line

class TinyParser(Parser):
    id = "tiny-test"
    name = "Tiny test operator"
    file_types = (".csv",)
    operators = ("Tiny Oil",)

    def detect(self, src):
        return 0.99 if "TINY OIL" in src.text.upper() else 0.0

    def parse(self, src):
        line = Line(prod_month="2025-01", owner_net=1.0)
        return [Statement(operator_name="Tiny Oil", lines=[line])]
"""


def run(capsys, *argv):
    code = main(list(argv))
    out = capsys.readouterr().out
    return code, [json.loads(line) for line in out.splitlines() if line.strip()]


def test_version(capsys):
    code, (obj,) = run(capsys, "version")
    assert code == 0
    assert obj["schema_version"] == 1


def test_list_parsers(capsys):
    _, (obj,) = run(capsys, "list-parsers")
    ids = {p["id"] for p in obj["parsers"]}
    assert {"generic-table", "generic-pdf-table", "form-1099-misc", "bank-deposits"} <= ids


def test_parse_many_files_json_lines(capsys, samples, tmp_path):
    missing = tmp_path / "nope.pdf"
    code, objs = run(
        capsys,
        "parse",
        str(samples / "demo-creek-resources" / "check-detail-2025-2026.csv"),
        str(samples / "tax-forms" / "1099-MISC-2025-demo-creek.pdf"),
        str(missing),
    )
    assert code == 2
    assert [o["ok"] for o in objs] == [True, True, False]
    assert objs[0]["parser"]["id"] == "generic-table"
    assert len(objs[0]["source"]["sha256"]) == 64
    assert objs[2]["error"]["code"] == "not_found"


def test_parse_pretty_single(capsys, samples):
    code = main(["parse", "--pretty", str(samples / "tax-forms" / "1099-MISC-2025-demo-creek.pdf")])
    out = capsys.readouterr().out
    assert code == 0
    assert out.startswith("{\n")
    assert json.loads(out)["documents"][0]["kind"] == "tax_form"


def test_unrecognized_and_unreadable(capsys, tmp_path):
    junk = tmp_path / "junk.csv"
    junk.write_text("a,b\n1,2\n")
    fake = tmp_path / "fake.pdf"
    fake.write_bytes(b"not a pdf")
    code, objs = run(capsys, "parse", str(junk), str(fake))
    assert code == 2
    assert objs[0]["error"]["code"] == "unrecognized"
    assert objs[1]["error"]["code"] == "unreadable"


def test_forced_unknown_parser(capsys, samples):
    _, (obj,) = run(
        capsys,
        "parse",
        "--parser",
        "nope",
        str(samples / "bank" / "checking-deposits-2025-2026.csv"),
    )
    assert obj["error"]["code"] == "unknown_parser"


def test_forced_parser_that_fails(capsys, samples):
    _, (obj,) = run(
        capsys, "parse", "--parser", "bank-deposits",
        str(samples / "demo-creek-resources" / "check-detail-2025-2026.csv"),
    )  # fmt: skip
    assert obj["error"]["code"] == "parse_failed"


def test_detect(capsys, samples):
    _, (obj,) = run(capsys, "detect", str(samples / "bank" / "checking-deposits-2025-2026.csv"))
    assert obj["scores"][0]["id"] == "bank-deposits"


def test_detect_unreadable(capsys, tmp_path):
    fake = tmp_path / "fake.pdf"
    fake.write_bytes(b"nope")
    code, (obj,) = run(capsys, "detect", str(fake))
    assert code == 2
    assert obj["error"]["code"] == "unreadable"


def test_plugin_folder(capsys, tmp_path):
    plugins = tmp_path / "plugins"
    plugins.mkdir()
    (plugins / "tiny.py").write_text(PLUGIN)
    (plugins / "broken.py").write_text("raise RuntimeError('boom')\n")
    (plugins / "_private.py").write_text("raise RuntimeError('never loaded')\n")
    data = tmp_path / "tiny.csv"
    data.write_text("TINY OIL\n")
    _, (listing,) = run(capsys, "list-parsers", "--plugin-dir", str(plugins))
    found = [p for p in listing["parsers"] if p["id"] == "tiny-test"]
    assert found and found[0]["origin"] == "folder"
    assert any("broken.py" in e for e in listing["load_errors"])
    assert not any("_private" in e for e in listing["load_errors"])
    _, (obj,) = run(capsys, "parse", "--plugin-dir", str(plugins), str(data))
    assert obj["ok"] and obj["parser"]["id"] == "tiny-test"
    assert obj["parser"]["origin"] == "folder"
    assert any("broken.py" in e for e in obj["plugin_errors"])


def test_requires_command():
    with pytest.raises(SystemExit):
        main([])
