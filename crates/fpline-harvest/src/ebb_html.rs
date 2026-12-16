//! Bounded, data-only table reader for archived EBB HTML. This is a strict
//! subset, not a browser. No script execution, URL resolution or markup repair.
//! Cells are byte locators into the original object. Discard all locators if
//! the document fails validation.
pub const MAX_HTML_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableError {
    TooLarge,
    Malformed,
    Unsupported,
    NoCells,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub row: usize,
    pub column: usize,
    pub header: bool,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableShape {
    pub rows: usize,
    pub cells: usize,
}

pub fn read_ebb_table(
    input: &[u8],
    mut on_cell: impl FnMut(Cell),
) -> Result<TableShape, TableError> {
    if input.len() > MAX_HTML_BYTES {
        return Err(TableError::TooLarge);
    }
    let mut table = false;
    let mut row = false;
    let mut pending: Option<(usize, bool)> = None;
    let (mut rows, mut cells, mut col) = (0, 0, 0);
    let mut pos = 0;
    while pos < input.len() {
        let start = pos;
        pos += 1;
        if input[start] != b'<' {
            continue;
        }
        if input[start..].starts_with(b"<!--") {
            pos = start + 4;
            let close = input[pos..]
                .windows(3)
                .position(|w| w == b"-->")
                .ok_or(TableError::Malformed)?;
            pos += close + 3;
            continue;
        }
        let closing = input.get(pos) == Some(&b'/');
        pos += usize::from(closing);
        let name_start = pos;
        while input
            .get(pos)
            .is_some_and(|b| !b.is_ascii_whitespace() && !matches!(b, b'/' | b'>'))
        {
            if matches!(input[pos], b'<' | b'\'' | b'"' | 0) {
                return Err(TableError::Malformed);
            }
            pos += 1;
        }
        let name = &input[name_start..pos];
        if name.is_empty() {
            return Err(TableError::Malformed);
        }
        // A quoted '>' does not end a tag. Each byte is consumed at most once.
        let mut quote = None;
        loop {
            let byte = *input.get(pos).ok_or(TableError::Malformed)?;
            pos += 1;
            match quote {
                Some(q) if byte == q => quote = None,
                Some(_) => (),
                None if matches!(byte, b'\'' | b'"') => quote = Some(byte),
                None if byte == b'>' => break,
                None if byte == b'<' || byte == 0 => return Err(TableError::Malformed),
                _ => (),
            }
        }
        let tag = |expected: &[u8]| name.eq_ignore_ascii_case(expected);
        if [
            b"script".as_slice(),
            b"style",
            b"textarea",
            b"title",
            b"template",
            b"iframe",
            b"noscript",
            b"plaintext",
            b"xmp",
            b"noembed",
            b"noframes",
            b"svg",
            b"math",
        ]
        .iter()
        .any(|v| tag(v))
        {
            return Err(TableError::Unsupported);
        }
        if tag(b"table") {
            if table != closing || row {
                return Err(TableError::Malformed);
            }
            table = !closing;
        } else if tag(b"tr") {
            if !table || row != closing || pending.is_some() {
                return Err(TableError::Malformed);
            }
            row = !closing;
            if row {
                col = 0;
            } else if col == 0 {
                return Err(TableError::Malformed);
            } else {
                rows += 1;
            }
        } else if tag(b"th") || tag(b"td") {
            let header = tag(b"th");
            if !row || pending.is_some() != closing {
                return Err(TableError::Malformed);
            }
            if let Some((offset, was_header)) = pending.take() {
                if header != was_header {
                    return Err(TableError::Malformed);
                }
                on_cell(Cell {
                    row: rows,
                    column: col,
                    header,
                    start: offset,
                    end: start,
                });
                cells += 1;
                col += 1;
            } else {
                pending = Some((pos, header));
            }
        }
    }
    if table || row || pending.is_some() {
        return Err(TableError::Malformed);
    }
    if cells == 0 {
        return Err(TableError::NoCells);
    }
    Ok(TableShape { rows, cells })
}

/// Count only well-formed tables. A truncated input never yields partial coverage.
pub fn scan_ebb_html_bounded(input: &[u8]) -> (usize, usize) {
    read_ebb_table(input, |_| ()).map_or((0, 0), |shape| (shape.rows, shape.cells))
}
