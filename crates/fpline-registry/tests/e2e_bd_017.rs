#![forbid(unsafe_code)]

use fpline_registry::{Digest, Registry, Rows, hash, run_cli};
use fpline_time::{CalendarEvidence, CivilDate, GasDayCalendar, LocalTime, ZoneDatabase, ZoneFile};
use std::{
    env,
    error::Error,
    io::{self, Write},
    path::Path,
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};

fn gas_day_handoff(args: &[&str]) -> Result<String, Box<dyn Error>> {
    let [path, registry_pin, snapshot_pin] = args else {
        return Err(io::Error::other(
            "gas-day handoff requires a file, registry digest and snapshot digest",
        )
        .into());
    };
    let registry = Registry::load("gas_day_calendars", &std::fs::read_to_string(path)?)?;
    if registry.digest() != registry_pin.parse::<Digest>()? || registry.epoch() != 1 {
        return Err(io::Error::other("gas-day registry digest or epoch mismatch").into());
    }
    let Rows::GasDayCalendars { calendars, .. } = registry.rows() else {
        return Err(io::Error::other("expected a gas-day calendar registry").into());
    };
    let [row] = calendars.as_slice() else {
        return Err(io::Error::other("expected one pinned gas-day calendar").into());
    };
    let file = ZoneFile::new(
        &row.zone,
        include_bytes!("../../fpline-time/fixtures/iana-2026c/America_Chicago.tzif"),
        row.tz_digest,
    )?;
    let zones = ZoneDatabase::from_files(&row.tz_release, vec![file], snapshot_pin.parse()?)?;
    let calendar = GasDayCalendar::new(
        row.id.parse()?,
        &row.zone,
        LocalTime::new(row.start.hour, row.start.minute, 0)?,
        zones.snapshot(),
        CalendarEvidence::synthetic(
            &row.source.reference,
            hash(include_bytes!("../fixtures/source.txt")),
        )?,
    )?;
    let spring = calendar.day("2027-03-13".parse::<CivilDate>()?, &zones)?;
    let fall = calendar.day("2027-11-06".parse::<CivilDate>()?, &zones)?;
    Ok(format!(
        "id={}\nscope={}\njurisdiction={}\nfrom={}\nto={}\nzone={}\nrelease={}\nsource={}\ntzif={}\nsnapshot={}\nspring_hours={}\nfall_hours={}\n",
        calendar.id(),
        row.scope,
        row.jurisdiction,
        row.effective.from.as_str(),
        row.effective.to.as_str(),
        calendar.zone(),
        spring.snapshot().release(),
        calendar.evidence().reference(),
        spring
            .snapshot()
            .file_digest(calendar.zone())
            .ok_or_else(|| io::Error::other("missing zone in snapshot"))?,
        calendar.snapshot_digest(),
        spring.hours()?,
        fall.hours()?,
    ))
}

#[test]
#[ignore = "invoked by the BD-017 shell driver through this Cargo test executable"]
fn bd017_library_probe() {
    let request = env::var("FPLINE_E2E_REGISTRY_REQUEST").expect("BD-017 probe request");
    let (operation, args) = request.split_once('\n').expect("operation and arguments");
    let args: Vec<_> = args.split('\n').collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = match operation {
        "registry-check" => run_cli(
            &args.iter().copied().map(Into::into).collect::<Vec<_>>(),
            &mut out,
            &mut err,
        ),
        "gas-day-handoff" => match gas_day_handoff(&args) {
            Ok(report) => {
                out = report.into_bytes();
                0
            }
            Err(error) => {
                writeln!(&mut err, "{error}").expect("handoff error");
                2
            }
        },
        _ => panic!("unregistered BD-017 probe operation"),
    };
    let mut stream = io::stdout().lock();
    stream.write_all(b"\nBD017\tstdout\n").unwrap();
    stream.write_all(&out).unwrap();
    stream.write_all(b"\nBD017\tstderr\n").unwrap();
    stream.write_all(&err).unwrap();
    stream.write_all(b"\nBD017\tend\n").unwrap();
    stream.flush().unwrap();
    process::exit(status);
}

#[test]
fn e2e_bd_017_registry_check() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let log = env::temp_dir().join(format!("fpline-bd-017-{}-{stamp}.ndjson", process::id()));
    let result = Command::new("bash")
        .arg(root.join("tests/e2e/bd-017-registry-check.sh"))
        .current_dir(&root)
        .env("FPLINE_REGISTRY_TEST_BIN", env::current_exe().unwrap())
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .expect("run BD-017 registry verification");
    assert!(
        result.status.success(),
        "BD-017 failed ({}) at {}\n{}\n{}",
        result.status,
        log.display(),
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    io::stdout()
        .lock()
        .write_all(&result.stdout)
        .expect("cite the validated BD-017 receipt");
}
