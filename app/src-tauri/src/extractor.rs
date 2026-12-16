//! Runs `wellstub-extract` (the Python parser engine) and reads its JSON output.
//!
//! Where the extractor comes from, in order:
//! 1. `WELLSTUB_EXTRACTOR`: a path to an executable, or a command line such as
//!    `python3 -m wellstub_parsers`;
//! 2. the sidecar bundled next to the Wellstub executable;
//! 3. `wellstub-extract` on `PATH` (installed with pip);
//! 4. `python3 -m wellstub_parsers` / `python -m wellstub_parsers`.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};

/// Files per extractor process; keeps command lines short on Windows.
const BATCH: usize = 40;

// ----------------------------------------------------------------- output model

#[derive(Debug, Clone, Deserialize)]
pub struct ExtractResult {
    pub ok: bool,
    pub source: SourceInfo,
    pub parser: Option<ParserRef>,
    #[serde(default)]
    pub documents: Vec<Document>,
    #[serde(default)]
    pub warnings: Vec<String>,
    pub error: Option<ExtractError>,
    #[serde(default)]
    pub plugin_errors: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SourceInfo {
    pub path: String,
    pub file_name: String,
    pub sha256: Option<String>,
    pub kind: Option<String>,
    pub pages: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParserRef {
    pub id: String,
    pub name: String,
    pub version: String,
    pub confidence: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExtractError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Document {
    Statement(StatementDoc),
    TaxForm(TaxFormDoc),
    Deposits(DepositsDoc),
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatementDoc {
    pub operator_name: String,
    #[serde(default)]
    pub lines: Vec<LineDoc>,
    pub owner_name: Option<String>,
    pub owner_no: Option<String>,
    pub check_no: Option<String>,
    pub check_date: Option<String>,
    pub check_amount: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LineDoc {
    pub prod_month: String,
    #[serde(default = "default_product")]
    pub product: String,
    pub property_no: Option<String>,
    pub well_name: Option<String>,
    #[serde(default = "default_interest")]
    pub interest_type: String,
    pub decimal: Option<f64>,
    pub volume: Option<f64>,
    pub unit: Option<String>,
    pub price: Option<f64>,
    pub gross_value: Option<f64>,
    pub owner_gross: Option<f64>,
    pub owner_taxes: Option<f64>,
    pub owner_deductions: Option<f64>,
    pub owner_net: Option<f64>,
    #[serde(default)]
    pub charges: Vec<ChargeDoc>,
    pub api_no: Option<String>,
    pub county: Option<String>,
    pub state: Option<String>,
    pub page: Option<i64>,
    pub raw: Option<String>,
}

fn default_product() -> String {
    "other".into()
}
fn default_interest() -> String {
    "RI".into()
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChargeDoc {
    pub kind: String,
    pub category: String,
    pub label: String,
    pub amount: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TaxFormDoc {
    pub payer_name: String,
    pub tax_year: i64,
    pub royalties: f64,
    #[serde(default = "default_form")]
    pub form: String,
    pub payer_tin: Option<String>,
    pub recipient_name: Option<String>,
    pub federal_withheld: Option<f64>,
    pub state_withheld: Option<f64>,
}

fn default_form() -> String {
    "1099-MISC".into()
}

#[derive(Debug, Clone, Deserialize)]
pub struct DepositsDoc {
    #[serde(default)]
    pub deposits: Vec<DepositDoc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DepositDoc {
    pub date: String,
    pub amount: f64,
    pub payer: Option<String>,
    pub reference: Option<String>,
    pub check_no: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParserInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    #[serde(default)]
    pub file_types: Vec<String>,
    #[serde(default)]
    pub operators: Vec<String>,
    pub origin: String,
    pub location: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParserList {
    pub parsers: Vec<ParserInfo>,
    #[serde(default)]
    pub load_errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtractorStatus {
    pub available: bool,
    pub command: String,
    pub version: Option<String>,
    pub error: Option<String>,
}

// ------------------------------------------------------------------ invocation

#[derive(Debug, Clone)]
pub struct Extractor {
    program: PathBuf,
    base_args: Vec<String>,
    plugin_dir: Option<PathBuf>,
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "wellstub-extract.exe"
    } else {
        "wellstub-extract"
    }
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
}

fn command(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

impl Extractor {
    pub fn new(program: impl Into<PathBuf>, base_args: Vec<String>) -> Self {
        Self {
            program: program.into(),
            base_args,
            plugin_dir: None,
        }
    }

    pub fn with_plugin_dir(mut self, dir: Option<PathBuf>) -> Self {
        self.plugin_dir = dir;
        self
    }

    /// Find an extractor using the order documented at the top of this module.
    pub fn locate() -> Option<Self> {
        if let Ok(spec) = std::env::var("WELLSTUB_EXTRACTOR") {
            let spec = spec.trim();
            if !spec.is_empty() {
                if Path::new(spec).is_file() {
                    return Some(Self::new(spec, vec![]));
                }
                let mut parts = spec.split_whitespace().map(String::from);
                let program = parts.next()?;
                return Some(Self::new(program, parts.collect()));
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let sidecar = dir.join(exe_name());
                if sidecar.is_file() {
                    return Some(Self::new(sidecar, vec![]));
                }
            }
        }
        if let Some(p) = which(exe_name()) {
            return Some(Self::new(p, vec![]));
        }
        for py in ["python3", "python"] {
            let candidate = Self::new(py, vec!["-m".into(), "wellstub_parsers".into()]);
            if candidate.version().is_ok() {
                return Some(candidate);
            }
        }
        None
    }

    pub fn describe(&self) -> String {
        let mut s = self.program.display().to_string();
        for a in &self.base_args {
            s.push(' ');
            s.push_str(a);
        }
        s
    }

    fn cmd(&self, sub: &str) -> Command {
        let mut cmd = command(&self.program);
        cmd.args(&self.base_args).arg(sub);
        if sub != "version" {
            if let Some(dir) = &self.plugin_dir {
                cmd.arg("--plugin-dir").arg(dir);
            }
        }
        cmd.stdin(Stdio::null());
        cmd
    }

    pub fn version(&self) -> Result<String> {
        let out = self
            .cmd("version")
            .stderr(Stdio::null())
            .output()
            .map_err(|e| AppError::Extractor(format!("cannot start {}: {e}", self.describe())))?;
        if !out.status.success() {
            return Err(AppError::Extractor(format!(
                "{} exited with {}",
                self.describe(),
                out.status
            )));
        }
        let v: serde_json::Value = serde_json::from_slice(&out.stdout)?;
        Ok(v["extractor_version"]
            .as_str()
            .unwrap_or("unknown")
            .to_string())
    }

    pub fn status(&self) -> ExtractorStatus {
        match self.version() {
            Ok(v) => ExtractorStatus {
                available: true,
                command: self.describe(),
                version: Some(v),
                error: None,
            },
            Err(e) => ExtractorStatus {
                available: false,
                command: self.describe(),
                version: None,
                error: Some(e.to_string()),
            },
        }
    }

    pub fn list_parsers(&self) -> Result<ParserList> {
        let out = self
            .cmd("list-parsers")
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| AppError::Extractor(format!("cannot start {}: {e}", self.describe())))?;
        if !out.status.success() {
            return Err(AppError::Extractor(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ));
        }
        Ok(serde_json::from_slice(&out.stdout)?)
    }

    /// Parse files, calling `on_result` as each file's JSON line arrives.
    pub fn parse_files(
        &self,
        files: &[PathBuf],
        mut on_result: impl FnMut(ExtractResult),
    ) -> Result<()> {
        for chunk in files.chunks(BATCH) {
            let mut child = self
                .cmd("parse")
                .args(chunk)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| {
                    AppError::Extractor(format!("cannot start {}: {e}", self.describe()))
                })?;
            let stdout = child.stdout.take().expect("piped stdout");
            let stderr = child.stderr.take().expect("piped stderr");
            let err_thread = std::thread::spawn(move || {
                let mut s = String::new();
                let _ = std::io::Read::read_to_string(&mut BufReader::new(stderr), &mut s);
                s
            });
            let mut seen = 0usize;
            for line in BufReader::new(stdout).lines() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                let result: ExtractResult = serde_json::from_str(&line)?;
                seen += 1;
                on_result(result);
            }
            let status = child.wait()?;
            let stderr = err_thread.join().unwrap_or_default();
            if seen < chunk.len() {
                // The extractor crashed part-way; report the files it never answered for.
                let reason = if stderr.trim().is_empty() {
                    format!("the extractor stopped unexpectedly ({status})")
                } else {
                    stderr.lines().last().unwrap_or_default().to_string()
                };
                for path in &chunk[seen..] {
                    on_result(failed(path, "internal", &reason));
                }
            }
        }
        Ok(())
    }
}

pub fn failed(path: &Path, code: &str, message: &str) -> ExtractResult {
    ExtractResult {
        ok: false,
        source: SourceInfo {
            path: path.display().to_string(),
            file_name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            sha256: None,
            kind: None,
            pages: None,
        },
        parser: None,
        documents: vec![],
        warnings: vec![],
        error: Some(ExtractError {
            code: code.into(),
            message: message.into(),
        }),
        plugin_errors: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_extractor_output() {
        let json = r#"{"ok":true,"schema_version":1,"extractor_version":"1.0.0",
          "source":{"path":"/x/a.csv","file_name":"a.csv","sha256":"ab","kind":"csv","pages":null},
          "parser":{"id":"generic-table","name":"G","version":"1.0.0","origin":"builtin","confidence":0.7},
          "documents":[
            {"kind":"statement","operator_name":"Acme","owner_name":null,"owner_no":null,
             "check_no":"1","check_date":"2025-01-02","check_amount":10.0,
             "lines":[{"prod_month":"2024-11","product":"oil","property_no":"1","well_name":"W",
               "interest_type":"RI","decimal":0.001,"volume":1.0,"unit":"BBL","price":70.0,
               "gross_value":70.0,"owner_gross":0.07,"owner_taxes":0.0,"owner_deductions":0.0,
               "owner_net":0.07,"charges":[{"kind":"tax","category":"severance","label":"Sev","amount":0.01}],
               "api_no":null,"county":null,"state":null,"page":1,"raw":"x"}]},
            {"kind":"tax_form","payer_name":"Acme","tax_year":2025,"royalties":1.5,"form":"1099-MISC",
             "payer_tin":null,"recipient_name":null,"federal_withheld":null,"state_withheld":null},
            {"kind":"deposits","deposits":[{"date":"2025-01-03","amount":10.0,"payer":"ACME","reference":"r","check_no":"1"}]}
          ],"warnings":[]}"#;
        let r: ExtractResult = serde_json::from_str(json).unwrap();
        assert!(r.ok);
        assert_eq!(r.documents.len(), 3);
        assert!(matches!(&r.documents[0], Document::Statement(s) if s.lines.len() == 1));
        assert!(matches!(&r.documents[1], Document::TaxForm(t) if t.tax_year == 2025));
        assert!(matches!(&r.documents[2], Document::Deposits(d) if d.deposits.len() == 1));
    }

    #[test]
    fn deserializes_error_output() {
        let json = r#"{"ok":false,"schema_version":1,"extractor_version":"1.0.0",
          "source":{"path":"/x/a.pdf","file_name":"a.pdf"},
          "error":{"code":"unrecognized","message":"No parser"},"candidates":[]}"#;
        let r: ExtractResult = serde_json::from_str(json).unwrap();
        assert!(!r.ok);
        assert_eq!(r.error.unwrap().code, "unrecognized");
    }

    #[test]
    fn missing_program_reports_unavailable() {
        let ex = Extractor::new("/definitely/not/here/wellstub-extract", vec![]);
        let st = ex.status();
        assert!(!st.available);
        assert!(st.error.unwrap().contains("cannot start"));
    }
}
