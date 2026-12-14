#![forbid(unsafe_code)]

use fpline_registry::{
    Citation, Digest, EvidenceOrigin, HashAlgorithm, Registry, RollConvention, Weekday, hash,
    run_cli,
};
use fpline_time::business::{
    BusinessCalendarRegistry, BusinessCalendarSpec, BusinessDayCalendar, CalendarRequest,
    CalendarScope, CalendarSource, DateRange, HolidayObservance, RollConvention as TimeRoll,
};
use fpline_time::{CalendarEvidence, CivilDate, GasDayCalendar, LocalTime, ZoneDatabase, ZoneFile};
use std::{
    env,
    error::Error,
    io::{self, Write},
    path::Path,
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};

fn pinned_calendars(path: &str, registry_pin: &str) -> Result<Registry, Box<dyn Error>> {
    let registry = Registry::load("gas_day_calendars", &std::fs::read_to_string(path)?)?;
    if registry.digest() != registry_pin.parse::<Digest>()? || registry.epoch() != 1 {
        return Err(io::Error::other("gas-day registry digest or epoch mismatch").into());
    }
    let fpline_registry::Rows::GasDayCalendars {
        calendars,
        business_days,
    } = registry.rows()
    else {
        return Err(io::Error::other("expected a gas-day calendar registry").into());
    };
    if calendars.len() != 1 || business_days.len() != 2 {
        return Err(io::Error::other("expected one gas-day and two business-day fixtures").into());
    }
    Ok(registry)
}

fn fixture_digest(citation: &Citation, sha256: &str) -> Result<Digest, io::Error> {
    if citation.origin != EvidenceOrigin::Synthetic
        || citation.locator != "fixture:source.txt"
        || citation.digest.algorithm != HashAlgorithm::Sha256
        || citation.digest.hex != sha256
    {
        return Err(io::Error::other("calendar source citation mismatch"));
    }
    Ok(hash(include_bytes!("../fixtures/source.txt")))
}

fn gas_day_handoff(args: &[&str]) -> Result<String, Box<dyn Error>> {
    let [path, registry_pin, sha256, snapshot_pin] = args else {
        return Err(
            io::Error::other("expected registry file, registry, source and snapshot pins").into(),
        );
    };
    let registry = pinned_calendars(path, registry_pin)?;
    let edition = |date| registry.gas_day_calendar("PIPE-SYNTHETIC-1", "US", date);
    let row = edition("2027-03-13").ok_or_else(|| io::Error::other("missing spring edition"))?;
    if edition("2027-11-06") != Some(row) {
        return Err(io::Error::other("fall date requires another calendar edition").into());
    }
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
        CalendarEvidence::synthetic(&row.source.reference, fixture_digest(&row.source, sha256)?)?,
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

fn business_day_handoff(args: &[&str]) -> Result<String, Box<dyn Error>> {
    let [path, pin, sha256, scope, jurisdiction, date] = args else {
        return Err(
            io::Error::other("expected calendar pins, scope, jurisdiction and date").into(),
        );
    };
    let registry = pinned_calendars(path, pin)?;
    let row = registry.business_day_calendar(scope, jurisdiction, date)?;
    let request = CalendarRequest::new(
        row.id.parse()?,
        CalendarScope::new(&row.jurisdiction, &row.scope, &row.governing_rule)?,
        &row.zone,
    )?;
    let mut sources = Vec::new();
    for citation in std::iter::once(&row.source).chain(row.holidays.iter().map(|h| &h.source)) {
        sources.push(CalendarSource::new(
            &citation.reference,
            fixture_digest(citation, sha256)?,
        )?);
    }
    let calendar = BusinessDayCalendar::new(BusinessCalendarSpec {
        request: request.clone(),
        epoch: registry.epoch(),
        effective: DateRange::new(
            row.effective.from.as_str().parse()?,
            row.effective.to.as_str().parse()?,
        )?,
        weekend: row
            .weekend
            .iter()
            .map(|day| match day {
                Weekday::Monday => 1,
                Weekday::Tuesday => 2,
                Weekday::Wednesday => 3,
                Weekday::Thursday => 4,
                Weekday::Friday => 5,
                Weekday::Saturday => 6,
                Weekday::Sunday => 7,
            })
            .collect(),
        // The registry already supplies observed closures. Applying a second
        // weekend adjustment would change the authority's explicit dates.
        holidays: row
            .holidays
            .iter()
            .map(|h| h.observed.as_str().parse())
            .collect::<Result<_, _>>()?,
        observance: HolidayObservance::ListedDates,
        roll: match row.roll {
            RollConvention::Following => TimeRoll::Following,
            RollConvention::Preceding => TimeRoll::Preceding,
            RollConvention::Unadjusted => TimeRoll::Unadjusted,
        },
        sources,
    })?;
    let digest = calendar.digest();
    let calendars = BusinessCalendarRegistry::new(vec![calendar])?;
    let rolled = calendars.roll(&request, date.parse()?)?;
    let [receipt] = rolled.calendars() else {
        return Err(io::Error::other("expected one business calendar receipt").into());
    };
    if receipt.digest() != digest || receipt.request() != &request {
        return Err(io::Error::other("business calendar receipt mismatch").into());
    }
    let scope = receipt.request().scope();
    let source = receipt
        .sources()
        .iter()
        .find(|src| src.reference() == row.source.reference)
        .ok_or_else(|| io::Error::other("missing governing calendar source"))?;
    Ok(format!(
        "id={}\nscope={}\njurisdiction={}\nrule={}\nfrom={}\nto={}\nepoch={}\nsource={}\nrolled={}\n",
        receipt.request().id(),
        scope.authority(),
        scope.jurisdiction(),
        scope.rule(),
        receipt.effective().from(),
        receipt.effective().to(),
        receipt.epoch(),
        source.digest(),
        rolled.date(),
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
        "gas-day-handoff" | "business-day-handoff" => {
            let probe = if operation == "gas-day-handoff" {
                gas_day_handoff
            } else {
                business_day_handoff
            };
            match probe(&args) {
                Ok(report) => {
                    out = report.into_bytes();
                    0
                }
                Err(error) => {
                    writeln!(&mut err, "{error}").expect("handoff error");
                    2
                }
            }
        }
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
