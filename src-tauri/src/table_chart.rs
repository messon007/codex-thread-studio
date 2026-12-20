//! Bounded chart projection shared by the native reader and table gateway.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub value: usize,
    /// None selects the original row number.
    pub label: Option<usize>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct ChartPoint {
    pub label: String,
    pub value: f64,
}
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chart {
    pub column: String,
    pub max_abs: f64,
    pub points: Vec<ChartPoint>,
    pub fields: Vec<String>,
    pub selection: Selection,
}

pub fn project<'a>(
    columns: usize,
    rows: usize,
    offset: usize,
    header: impl Fn(usize) -> &'a str,
    cell: impl Fn(usize, usize) -> Option<&'a str>,
    selection: Option<Selection>,
) -> Option<Chart> {
    if columns == 0 || columns > 512 {
        return None;
    }
    let numeric = |row, col| {
        cell(row, col)?
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
    };
    let selection = if let Some(choice) = selection {
        if choice.value >= columns || choice.label.is_some_and(|i| i >= columns) {
            return None;
        }
        choice
    } else {
        let value = (0..columns).find(|&col| {
            (0..rows)
                .filter_map(|row| numeric(row, col))
                .take(2)
                .count()
                >= rows.clamp(1, 2)
        })?;
        Selection {
            value,
            label: (value > 0).then_some(0),
        }
    };
    let col = selection.value;
    let points: Vec<_> = (0..rows)
        .filter_map(|row| {
            let value = numeric(row, col)?;
            let name = selection.label.and_then(|i| cell(row, i)).unwrap_or("");
            let label = if name.is_empty() {
                (offset + row + 1).to_string()
            } else {
                name.chars().take(160).collect()
            };
            Some(ChartPoint { label, value })
        })
        .take(100)
        .collect();
    let max_abs = points
        .iter()
        .map(|point| point.value.abs())
        .fold(0.0_f64, f64::max);
    let fields: Vec<String> = (0..columns)
        .map(|i| header(i).chars().take(160).collect())
        .collect();
    Some(Chart {
        column: fields[col].clone(),
        fields,
        selection,
        points,
        max_abs: if max_abs == 0.0 { 1.0 } else { max_abs },
    })
}

#[cfg(test)]
mod selection_tests {
    use super::*;
    #[test]
    fn field_indexes_are_scoped_to_display_order_and_keep_sparse_rows() {
        let data = [
            ["left", "3", "4"],
            ["right", "5", "NaN"],
            ["last", "7", "-6"],
        ];
        let make = |value, label| {
            project(
                3,
                3,
                50,
                |i| ["label", "same", "same"][i],
                |row, col| Some(data[row][col]),
                Some(Selection { value, label }),
            )
        };
        let chart = make(2, Some(0)).unwrap();
        assert_eq!(chart.points.len(), 2);
        assert_eq!(chart.points[1].label, "last");
        assert_eq!(chart.points[1].value, -6.0);
        assert_eq!(chart.max_abs, 6.);
        assert_eq!(make(2, None).unwrap().points[1].label, "53");
        assert!(make(0, None).unwrap().points.is_empty());
        assert!(make(3, None).is_none());
        assert!(make(0, Some(3)).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visible_numeric_columns_skip_empty_and_nonfinite_values() {
        let data = [["one", "5", "NaN"], ["two", "-3", "0"], ["three", "", "0"]];
        let select = |visible: &[usize]| {
            project(
                visible.len(),
                data.len(),
                50,
                |i| ["name", "score", "other"][visible[i]],
                |r, c| Some(data[r][visible[c]]),
                None,
            )
        };
        let chart = select(&[0, 1, 2]).unwrap();
        assert_eq!(chart.column, "score");
        assert_eq!(chart.points[1].label, "two");
        assert_eq!(chart.points[1].value, -3.);
        let projected = select(&[2]).unwrap();
        assert_eq!(projected.column, "other");
        assert_eq!(projected.points[0].label, "52");
        assert_eq!(projected.max_abs, 1.);
        assert!(select(&[0]).is_none());
        assert!(project(1, 0, 0, |_| "n", |_, _| None, None).is_none());
        assert_eq!(
            project(1, 101, 0, |_| "n", |_, _| Some("1"), None)
                .unwrap()
                .points
                .len(),
            100
        );
    }
}
