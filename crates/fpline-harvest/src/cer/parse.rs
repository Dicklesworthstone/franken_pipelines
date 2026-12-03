use super::{csv::Reader, *};
use fpline_core::hash::sha256_bytes;

impl CerGasSnapshot {
    /// Parse all records or return one bounded error. Byte SHA, exact header,
    /// calendar redundancy and exact decimal representation are checked before
    /// any snapshot is returned. Duplicate observations stay duplicate.
    #[doc = "fpline-fuzz-entry: cer_csv"]
    pub fn parse(
        bytes: &[u8],
        schema: CerGasSchema,
        capture: CerCapture,
    ) -> Result<Self, CerError> {
        if bytes.len() > MAX_CER_BYTES {
            return Err(CerError::Limit);
        }
        if sha256_bytes(bytes) != *capture.source_sha256.as_bytes() {
            return Err(CerError::DigestMismatch);
        }
        let admission = capture.admission.fingerprint()?;
        if capture.revision == 0
            || !capture.source_key.starts_with("cer.throughput.")
            || capture.source_key.len() > 128
            || capture.source_key.len() <= "cer.throughput.".len()
            || !capture
                .source_key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            || capture
                .scope
                .observation_policy
                .as_bytes()
                .iter()
                .all(|b| *b == 0)
        {
            return Err(CerError::InvalidCapture);
        }
        let mut reader = Reader::new(bytes)?;
        let header = reader.next()?.ok_or(CerError::SchemaDrift)?;
        if header
            .fields
            .iter()
            .map(|field| &field.value)
            .ne(schema.headers.iter())
        {
            return Err(CerError::SchemaDrift);
        }
        let mut rows = Vec::new();
        while let Some(record) = reader.next()? {
            if rows.len() >= MAX_CER_ROWS {
                return Err(CerError::Limit);
            }
            if record.fields.len() != schema.headers.len() {
                return Err(CerError::SchemaDrift);
            }
            let fields: BTreeMap<_, _> =
                schema.headers.iter().cloned().zip(record.fields).collect();
            let date =
                crate::catalog::date(&fields["Date"].value).map_err(|_| CerError::InvalidDate)?;
            for (name, value) in [
                ("Day", i32::from(date.day())),
                ("Month", i32::from(date.month())),
                ("Year", date.year()),
            ] {
                if let Some(field) = fields.get(name) {
                    if field
                        .value
                        .parse::<i32>()
                        .map_err(|_| CerError::InvalidDate)?
                        != value
                    {
                        return Err(CerError::InvalidDate);
                    }
                }
            }
            let identity = |name: &str| -> Result<String, CerError> {
                let value = &fields[name].value;
                if value.is_empty() {
                    return Err(CerError::SchemaDrift);
                }
                Ok(value.clone())
            };
            let key = CerSeriesKey {
                company: identity("Company")?,
                pipeline: identity("Pipeline")?,
                point: identity("Key Point")?,
                direction: identity("Direction Of Flow")?,
                trade_type: identity("Trade Type")?,
                commodity: fields.get("Commodity").map(|field| field.value.clone()),
                product: fields.get("Product").map(|field| field.value.clone()),
            };
            let quantity = |name: &str, unit| -> Result<Option<CerDecimal>, CerError> {
                let Some(field) = fields.get(name) else {
                    return Ok(None);
                };
                let Some(value) = decimal(&field.value)? else {
                    return Ok(None);
                };
                Ok(Some(CerDecimal {
                    value,
                    raw_token: field.raw_token.clone(),
                    source_text: field.value.clone(),
                    unit,
                }))
            };
            let number = rows.len() as u64 + 1;
            rows.push(CerGasRow {
                date,
                key,
                volume: quantity(
                    "Throughput (1000 m3/d)",
                    CerQuantityUnit::ThousandCubicMetresPerDay,
                )?,
                energy: quantity("Throughput (GJ/d)", CerQuantityUnit::GigajoulesPerDay)?,
                capacity_volume: quantity(
                    "Capacity (1000 m3/d)",
                    CerQuantityUnit::ThousandCubicMetresPerDay,
                )?,
                capacity_energy: quantity("Capacity (GJ/d)", CerQuantityUnit::GigajoulesPerDay)?,
                record: number,
                locator: format!(
                    "csv@1:record={number};bytes={}..{}",
                    record.span.start, record.span.end
                ),
                fields,
            });
        }
        if rows.is_empty() {
            return Err(CerError::NoObservation);
        }
        let mut canonical = b"fpline.cer-gas-snapshot/1\0".to_vec();
        canonical.extend_from_slice(schema.digest.as_bytes());
        for source in [
            capture.source_sha256,
            capture.revision_source,
            capture.publication_source,
        ] {
            canonical.extend_from_slice(source.as_bytes());
        }
        canonical.extend_from_slice(&capture.revision.to_le_bytes());
        canonical.extend_from_slice(admission.as_bytes());
        canonical.extend_from_slice(&capture.scope.world.to_canonical_bytes());
        put_text(&mut canonical, capture.scope.context.as_str());
        put_text(&mut canonical, capture.scope.principal.as_str());
        canonical.extend_from_slice(capture.scope.observation_policy.as_bytes());
        put_text(&mut canonical, &capture.source_key);
        canonical.extend_from_slice(&capture.retrieved_at.unix_seconds().to_le_bytes());
        put_availability(&mut canonical, capture.publication);
        Ok(Self {
            schema,
            capture,
            rows,
            digest: hash(&canonical),
        })
    }

    /// Explain the convention without rewriting reported observations. Fixed
    /// conventions remain fixed on zero-flow days. Exceptions must match exact
    /// bytes, series, date and record; a broad year or point exception is invalid.
    pub fn check_heat(
        &self,
        key: &CerSeriesKey,
        basis: CerHeatBasis,
        exceptions: &[CerHeatException],
    ) -> Result<CerHeatCheck, CerError> {
        if exceptions.len() > MAX_CER_ROWS {
            return Err(CerError::Limit);
        }
        match &basis {
            CerHeatBasis::Fixed {
                gj_per_thousand_m3, ..
            } if !gj_per_thousand_m3.is_positive() => return Err(CerError::InvalidHeatBasis),
            CerHeatBasis::Daily { .. } if !exceptions.is_empty() => {
                return Err(CerError::InvalidHeatBasis);
            }
            _ => {}
        }
        let selected: BTreeMap<_, _> = self
            .rows
            .iter()
            .filter(|row| &row.key == key)
            .map(|row| (row.record, row))
            .collect();
        if selected.is_empty() {
            return Err(CerError::NoObservation);
        }
        let mut listed = BTreeMap::new();
        for exception in exceptions {
            let Some(row) = selected.get(&exception.record) else {
                return Err(CerError::InvalidHeatBasis);
            };
            if exception.source_sha256 != self.capture.source_sha256
                || &exception.key != key
                || exception.date != row.date
                || listed
                    .insert(exception.record, exception.evidence)
                    .is_some()
            {
                return Err(CerError::InvalidHeatBasis);
            }
        }
        let mut rows = Vec::with_capacity(selected.len());
        for (record, row) in selected {
            let result = if let Some(evidence) = listed.get(&record) {
                CerHeatDisposition::ListedException {
                    evidence: *evidence,
                }
            } else if let (Some(volume), Some(energy)) = (&row.volume, &row.energy) {
                match &basis {
                    CerHeatBasis::Fixed {
                        gj_per_thousand_m3, ..
                    } => {
                        let expected_gj = volume.value.checked_mul(*gj_per_thousand_m3)?;
                        let signed_delta_gj = energy.value.checked_sub(expected_gj)?;
                        let within_point_zero_one = signed_delta_gj.numerator().unsigned_abs()
                            <= signed_delta_gj.denominator() / 100;
                        CerHeatDisposition::FixedComparison {
                            expected_gj,
                            reported_gj: energy.value,
                            signed_delta_gj,
                            within_point_zero_one,
                        }
                    }
                    CerHeatBasis::Daily { .. } => CerHeatDisposition::Daily {
                        implied_gj_per_thousand_m3: if volume.value == Rational::ZERO {
                            None
                        } else {
                            Some(energy.value.checked_div(volume.value)?)
                        },
                    },
                }
            } else {
                CerHeatDisposition::MissingObservation
            };
            rows.push((record, row.date, result));
        }
        Ok(CerHeatCheck {
            source_sha256: self.capture.source_sha256,
            key: key.clone(),
            basis,
            rows,
        })
    }
}

/// Finite signed decimal/scientific syntax, exactly represented within i128 /
/// u128. Blank stays missing. No NaN, grouping, unit suffix or float conversion.
fn decimal(source: &str) -> Result<Option<Rational>, CerError> {
    let text = source.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if !text.is_ascii() || text.len() > 128 {
        return Err(CerError::InvalidNumber);
    }
    let (mantissa, exponent) = if let Some(index) = text.find(['e', 'E']) {
        let exponent = text[index + 1..]
            .parse::<i32>()
            .map_err(|_| CerError::InvalidNumber)?;
        if !(-38..=38).contains(&exponent) {
            return Err(CerError::InvalidNumber);
        }
        (&text[..index], exponent)
    } else {
        (text, 0)
    };
    let (negative, unsigned) = if let Some(rest) = mantissa.strip_prefix('-') {
        (true, rest)
    } else {
        (false, mantissa.strip_prefix('+').unwrap_or(mantissa))
    };
    let mut digits = String::new();
    if negative {
        digits.push('-');
    }
    let mut seen_dot = false;
    let mut fraction = 0_i32;
    let mut count = 0_usize;
    for byte in unsigned.bytes() {
        match byte {
            b'.' if !seen_dot => seen_dot = true,
            b'0'..=b'9' => {
                digits.push(char::from(byte));
                count += 1;
                if seen_dot {
                    fraction += 1;
                }
            }
            _ => return Err(CerError::InvalidNumber),
        }
    }
    if count == 0 {
        return Err(CerError::InvalidNumber);
    }
    let value = digits
        .parse::<i128>()
        .map_err(|_| CerError::InvalidNumber)?;
    let scale = fraction - exponent;
    let exact = if scale < 0 {
        let factor = 10_i128
            .checked_pow((-scale) as u32)
            .ok_or(CerError::InvalidNumber)?;
        Rational::from_integer(value.checked_mul(factor).ok_or(CerError::InvalidNumber)?)
    } else {
        if scale > 38 {
            return Err(CerError::InvalidNumber);
        }
        Rational::from_decimal(value, scale as u8).map_err(|_| CerError::InvalidNumber)?
    };
    Ok(Some(exact))
}
