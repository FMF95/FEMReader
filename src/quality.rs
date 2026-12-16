use crate::model::{ElementQuality, GridCard, Model, OptiStructCardKind, OptiStructItem};
use std::collections::{HashMap, HashSet};

type Point3 = [f64; 3];

#[derive(Debug, Clone, PartialEq)]
struct GridNode {
    internal_id: String,
    coordinates: Option<Point3>,
}

pub(crate) fn populate_element_data(models: &[Model], items: &mut [OptiStructItem]) {
    let mut grid_references = HashMap::<String, Vec<Option<String>>>::new();
    let mut ambiguous_references = HashSet::<String>::new();
    let mut qualities = HashMap::<String, ElementQuality>::new();
    let mut ambiguous_items = HashSet::<String>::new();

    for model in models {
        let file_ids = model
            .file_ids
            .iter()
            .map(String::as_str)
            .collect::<HashSet<_>>();
        let grids = model_grids(items, &file_ids);

        for item in items.iter() {
            let OptiStructItem::Card(card) = item else {
                continue;
            };
            if !file_ids.contains(card.location.file_id.as_str()) {
                continue;
            }
            let Some(node_ids) = card_grid_ids(&card.kind) else {
                continue;
            };

            let internal_ids = node_ids
                .into_iter()
                .map(|node_id| {
                    node_id.and_then(|id| {
                        grids
                            .get(&id)
                            .and_then(Option::as_ref)
                            .map(|grid| grid.internal_id.clone())
                    })
                })
                .collect::<Vec<_>>();
            if !ambiguous_references.contains(&card.id) {
                if let Some(previous) = grid_references.get(&card.id) {
                    if previous != &internal_ids {
                        grid_references.remove(&card.id);
                        ambiguous_references.insert(card.id.clone());
                    }
                } else {
                    grid_references.insert(card.id.clone(), internal_ids);
                }
            }

            let Some(quality) = quality_for_card(&card.kind, &grids) else {
                continue;
            };
            if ambiguous_items.contains(&card.id) {
                continue;
            }
            if let Some(previous) = qualities.get(&card.id) {
                if previous != &quality {
                    qualities.remove(&card.id);
                    ambiguous_items.insert(card.id.clone());
                }
            } else {
                qualities.insert(card.id.clone(), quality);
            }
        }
    }

    for item in items {
        let OptiStructItem::Card(card) = item else {
            continue;
        };
        if let Some(internal_ids) = grid_references.remove(&card.id) {
            card.grid_internal_ids = Some(internal_ids);
        }
        if let Some(quality) = qualities.remove(&card.id) {
            card.quality = Some(quality);
        }
    }
}

fn model_grids(
    items: &[OptiStructItem],
    file_ids: &HashSet<&str>,
) -> HashMap<i64, Option<GridNode>> {
    let mut grids = HashMap::<i64, Option<GridNode>>::new();

    for item in items {
        let OptiStructItem::Card(card) = item else {
            continue;
        };
        if !file_ids.contains(card.location.file_id.as_str()) {
            continue;
        }
        let OptiStructCardKind::Grid(grid) = &card.kind else {
            continue;
        };
        let Some(id) = grid.id else {
            continue;
        };
        let node = GridNode {
            internal_id: card.id.clone(),
            coordinates: grid_coordinates(grid),
        };

        grids
            .entry(id)
            .and_modify(|previous| *previous = None)
            .or_insert(Some(node));
    }

    grids
}

fn grid_coordinates(grid: &GridCard) -> Option<Point3> {
    if grid.cp.unwrap_or(0) != 0 {
        return None;
    }

    let point = [grid.x1?, grid.x2?, grid.x3?];
    point.iter().all(|value| value.is_finite()).then_some(point)
}

fn quality_for_card(
    kind: &OptiStructCardKind,
    grids: &HashMap<i64, Option<GridNode>>,
) -> Option<ElementQuality> {
    match kind {
        OptiStructCardKind::Cquad4(card) => {
            let points = [
                grid_point(grids, card.g1?)?,
                grid_point(grids, card.g2?)?,
                grid_point(grids, card.g3?)?,
                grid_point(grids, card.g4?)?,
            ];
            quad_quality(points)
        }
        OptiStructCardKind::Ctria3(card) => {
            let points = [
                grid_point(grids, card.g1?)?,
                grid_point(grids, card.g2?)?,
                grid_point(grids, card.g3?)?,
            ];
            tria_quality(points)
        }
        _ => None,
    }
}

fn grid_point(grids: &HashMap<i64, Option<GridNode>>, id: i64) -> Option<Point3> {
    grids.get(&id)?.as_ref()?.coordinates
}

fn card_grid_ids(kind: &OptiStructCardKind) -> Option<Vec<Option<i64>>> {
    match kind {
        OptiStructCardKind::Cquad4(card) => Some(vec![card.g1, card.g2, card.g3, card.g4]),
        OptiStructCardKind::Ctria3(card) => Some(vec![card.g1, card.g2, card.g3]),
        OptiStructCardKind::Cbush(card) => {
            let mut ids = vec![card.ga, card.gb];
            if card.g0.is_some() {
                ids.push(card.g0);
            }
            Some(ids)
        }
        OptiStructCardKind::Rbe2(card) => {
            let mut ids = vec![card.gn];
            ids.extend(card.gm.iter().copied());
            Some(ids)
        }
        OptiStructCardKind::Rbe3(card) => {
            let member_ids = parse_rbe3_grid_ids(&card.remaining_fields)?;
            let mut ids = vec![card.refgrid];
            ids.extend(member_ids.into_iter().map(Some));
            Some(ids)
        }
        _ => None,
    }
}

fn quad_quality(points: [Point3; 4]) -> Option<ElementQuality> {
    let edges = [
        distance(points[0], points[1]),
        distance(points[1], points[2]),
        distance(points[2], points[3]),
        distance(points[3], points[0]),
    ];
    let min_edge = edges.iter().copied().reduce(f64::min)?;
    let max_edge = edges.iter().copied().reduce(f64::max)?;
    if min_edge <= 0.0 || !max_edge.is_finite() {
        return None;
    }

    let angles = [
        angle_at(points[0], points[3], points[1])?,
        angle_at(points[1], points[0], points[2])?,
        angle_at(points[2], points[1], points[3])?,
        angle_at(points[3], points[2], points[0])?,
    ];
    let first_normal = cross(
        subtract(points[1], points[0]),
        subtract(points[2], points[0]),
    );
    let second_normal = cross(
        subtract(points[2], points[0]),
        subtract(points[3], points[0]),
    );
    let warpage = angle_between(first_normal, second_normal)?;
    let quality = ElementQuality {
        aspect_ratio: max_edge / min_edge,
        chordal_deviation: quad_chordal_deviation(points)?,
        jacobian: quad_jacobian(points)?,
        taper: quad_taper(points)?,
        warpage: Some(warpage),
        skew: angles
            .iter()
            .map(|angle| (angle - 90.0).abs())
            .reduce(f64::max)?,
        min_angle: angles.iter().copied().reduce(f64::min)?,
        max_angle: angles.iter().copied().reduce(f64::max)?,
    };

    quality_is_finite(&quality).then_some(quality)
}

fn tria_quality(points: [Point3; 3]) -> Option<ElementQuality> {
    let edges = [
        distance(points[0], points[1]),
        distance(points[1], points[2]),
        distance(points[2], points[0]),
    ];
    let max_edge = edges.iter().copied().reduce(f64::max)?;
    let area = norm(cross(
        subtract(points[1], points[0]),
        subtract(points[2], points[0]),
    )) / 2.0;
    if max_edge <= 0.0 || area <= f64::EPSILON * max_edge * max_edge {
        return None;
    }

    let angles = [
        angle_at(points[0], points[2], points[1])?,
        angle_at(points[1], points[0], points[2])?,
        angle_at(points[2], points[1], points[0])?,
    ];
    let quality = ElementQuality {
        aspect_ratio: max_edge * max_edge / (2.0 * area),
        chordal_deviation: 0.0,
        jacobian: 1.0,
        taper: 0.0,
        warpage: None,
        skew: angles
            .iter()
            .map(|angle| (angle - 60.0).abs())
            .reduce(f64::max)?,
        min_angle: angles.iter().copied().reduce(f64::min)?,
        max_angle: angles.iter().copied().reduce(f64::max)?,
    };

    quality_is_finite(&quality).then_some(quality)
}

fn quality_is_finite(quality: &ElementQuality) -> bool {
    quality.aspect_ratio.is_finite()
        && quality.chordal_deviation.is_finite()
        && quality.jacobian.is_finite()
        && quality.taper.is_finite()
        && quality.warpage.is_none_or(f64::is_finite)
        && quality.skew.is_finite()
        && quality.min_angle.is_finite()
        && quality.max_angle.is_finite()
}

fn quad_jacobian(points: [Point3; 4]) -> Option<f64> {
    let first_normal = cross(
        subtract(points[1], points[0]),
        subtract(points[2], points[0]),
    );
    let second_normal = cross(
        subtract(points[2], points[0]),
        subtract(points[3], points[0]),
    );
    let reference_normal = normalize([
        first_normal[0] + second_normal[0],
        first_normal[1] + second_normal[1],
        first_normal[2] + second_normal[2],
    ])?;
    let determinant_at = |xi, eta| {
        let d_xi = scale(
            add(
                scale(subtract(points[1], points[0]), 1.0 - eta),
                scale(subtract(points[2], points[3]), 1.0 + eta),
            ),
            0.25,
        );
        let d_eta = scale(
            add(
                scale(subtract(points[3], points[0]), 1.0 - xi),
                scale(subtract(points[2], points[1]), 1.0 + xi),
            ),
            0.25,
        );
        dot(cross(d_xi, d_eta), reference_normal)
    };
    let corner_coordinates = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let determinants = corner_coordinates.map(|(xi, eta)| determinant_at(xi, eta));
    let center_determinant = determinant_at(0.0, 0.0);
    if determinants.iter().any(|value| !value.is_finite()) {
        return None;
    }

    let min_determinant = determinants.iter().copied().reduce(f64::min)?;
    if !center_determinant.is_finite() || center_determinant <= 0.0 || min_determinant <= 0.0 {
        return Some(0.0);
    }
    Some((min_determinant / center_determinant).clamp(0.0, 1.0))
}

fn quad_chordal_deviation(points: [Point3; 4]) -> Option<f64> {
    let plane_normal = normalize(cross(
        subtract(points[1], points[0]),
        subtract(points[2], points[0]),
    ))?;
    let edge_midpoints = [
        midpoint(points[0], points[1]),
        midpoint(points[1], points[2]),
        midpoint(points[2], points[3]),
        midpoint(points[3], points[0]),
    ];
    edge_midpoints
        .iter()
        .map(|midpoint| dot(subtract(*midpoint, points[0]), plane_normal).abs())
        .reduce(f64::max)
}

fn quad_taper(points: [Point3; 4]) -> Option<f64> {
    let quad_area = triangle_area(points[0], points[1], points[2])
        + triangle_area(points[0], points[2], points[3]);
    if quad_area <= 0.0 || !quad_area.is_finite() {
        return None;
    }

    let corner_areas = [
        triangle_area(points[0], points[1], points[3]),
        triangle_area(points[1], points[2], points[0]),
        triangle_area(points[2], points[3], points[1]),
        triangle_area(points[3], points[0], points[2]),
    ];
    let min_corner_area = corner_areas.iter().copied().reduce(f64::min)?;
    Some((1.0 - min_corner_area / (quad_area / 2.0)).clamp(0.0, 1.0))
}

fn triangle_area(first: Point3, second: Point3, third: Point3) -> f64 {
    norm(cross(subtract(second, first), subtract(third, first))) / 2.0
}

fn midpoint(first: Point3, second: Point3) -> Point3 {
    scale(add(first, second), 0.5)
}

fn normalize(point: Point3) -> Option<Point3> {
    let magnitude = norm(point);
    if magnitude <= 0.0 || !magnitude.is_finite() {
        return None;
    }
    Some(scale(point, 1.0 / magnitude))
}

fn angle_at(vertex: Point3, first: Point3, second: Point3) -> Option<f64> {
    angle_between(subtract(first, vertex), subtract(second, vertex))
}

fn angle_between(first: Point3, second: Point3) -> Option<f64> {
    let denominator = norm(first) * norm(second);
    if denominator <= 0.0 || !denominator.is_finite() {
        return None;
    }
    Some(
        (dot(first, second) / denominator)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees(),
    )
}

fn distance(first: Point3, second: Point3) -> f64 {
    norm(subtract(first, second))
}

fn subtract(first: Point3, second: Point3) -> Point3 {
    [
        first[0] - second[0],
        first[1] - second[1],
        first[2] - second[2],
    ]
}

fn add(first: Point3, second: Point3) -> Point3 {
    [
        first[0] + second[0],
        first[1] + second[1],
        first[2] + second[2],
    ]
}

fn scale(point: Point3, factor: f64) -> Point3 {
    [point[0] * factor, point[1] * factor, point[2] * factor]
}

fn dot(first: Point3, second: Point3) -> f64 {
    first[0] * second[0] + first[1] * second[1] + first[2] * second[2]
}

fn cross(first: Point3, second: Point3) -> Point3 {
    [
        first[1] * second[2] - first[2] * second[1],
        first[2] * second[0] - first[0] * second[2],
        first[0] * second[1] - first[1] * second[0],
    ]
}

fn norm(point: Point3) -> f64 {
    dot(point, point).sqrt()
}

fn parse_rbe3_grid_ids(fields: &[String]) -> Option<Vec<i64>> {
    if fields.is_empty() {
        return Some(Vec::new());
    }

    let mut candidates = Vec::<Vec<i64>>::new();
    let mut budget = 4096;
    parse_rbe3_groups(0, fields, Vec::new(), &mut candidates, &mut budget);
    candidates.sort();
    candidates.dedup();
    (budget > 0 && candidates.len() == 1).then(|| candidates.remove(0))
}

fn parse_rbe3_groups(
    index: usize,
    fields: &[String],
    mut grid_ids: Vec<i64>,
    candidates: &mut Vec<Vec<i64>>,
    budget: &mut usize,
) {
    if candidates.len() > 1 || *budget == 0 {
        return;
    }
    *budget -= 1;

    if index == fields.len() {
        candidates.push(grid_ids);
        return;
    }

    if fields[index].eq_ignore_ascii_case("UM") {
        let members = &fields[index + 1..];
        if members.is_empty() || members.len() % 2 != 0 {
            return;
        }
        for pair in members.chunks_exact(2) {
            if !is_rbe3_component(&pair[1]) {
                return;
            }
            let Ok(grid_id) = pair[0].parse::<i64>() else {
                return;
            };
            grid_ids.push(grid_id);
        }
        candidates.push(grid_ids);
        return;
    }

    if fields.len() - index < 3
        || fields[index].parse::<f64>().is_err()
        || !is_rbe3_component(&fields[index + 1])
    {
        return;
    }

    for boundary in index + 3..=fields.len() {
        let member_fields = &fields[index + 2..boundary];
        if member_fields.is_empty() {
            continue;
        }
        let Ok(member_ids) = member_fields
            .iter()
            .map(|field| field.parse::<i64>())
            .collect::<Result<Vec<_>, _>>()
        else {
            continue;
        };
        let is_next_group = boundary == fields.len()
            || fields[boundary].eq_ignore_ascii_case("UM")
            || (fields.len() - boundary >= 2
                && fields[boundary].parse::<f64>().is_ok()
                && is_rbe3_component(&fields[boundary + 1]));
        if !is_next_group {
            continue;
        }

        let mut next_grid_ids = grid_ids.clone();
        next_grid_ids.extend(member_ids);
        parse_rbe3_groups(boundary, fields, next_grid_ids, candidates, budget);
        if candidates.len() > 1 || *budget == 0 {
            return;
        }
    }
}

fn is_rbe3_component(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| matches!(byte, b'0'..=b'6'))
}

#[cfg(test)]
mod tests {
    use super::populate_element_data;
    use crate::model::{Model, OptiStructCardKind, OptiStructItem, SolverKind};
    use crate::optistruct::parse_file_items;
    use std::path::Path;

    fn short_card(name: &str, values: &[&str]) -> String {
        values
            .chunks(9)
            .enumerate()
            .map(|(index, chunk)| {
                let mut line = if index == 0 {
                    format!("{name:<8}")
                } else {
                    "*       ".to_string()
                };
                for value in chunk {
                    line.push_str(&format!("{value:<8}"));
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn computes_quad_quality_using_grids_from_another_model_file() {
        let mut items = parse_file_items(
            "elements",
            Path::new("elements.fem"),
            "CQUAD4  20      1       1       2       3       4",
        );
        items.extend(parse_file_items(
            "nodes",
            Path::new("nodes.fem"),
            concat!(
                "GRID    1       0       0.0     0.0     0.0\n",
                "GRID    2       0       2.0     0.0     0.0\n",
                "GRID    3       0       2.0     1.0     0.0\n",
                "GRID    4       0       0.0     1.0     0.0"
            ),
        ));
        let model = Model {
            id: "model".to_string(),
            name: "model".to_string(),
            root_file_id: "elements".to_string(),
            file_ids: vec!["elements".to_string(), "nodes".to_string()],
            solver: SolverKind::OptiStruct,
        };

        populate_element_data(&[model], &mut items);

        let quality = items
            .iter()
            .find_map(|item| match item {
                OptiStructItem::Card(card) if card.card_name == "CQUAD4" => card.quality.as_ref(),
                _ => None,
            })
            .expect("quality should be calculated for the quad");
        let grid_internal_ids = items
            .iter()
            .filter_map(|item| match item {
                OptiStructItem::Card(card) if matches!(&card.kind, OptiStructCardKind::Grid(_)) => {
                    Some(card.id.clone())
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let actual_grid_internal_ids = items
            .iter()
            .find_map(|item| match item {
                OptiStructItem::Card(card) if card.card_name == "CQUAD4" => {
                    card.grid_internal_ids.as_ref()
                }
                _ => None,
            })
            .expect("the quad should retain its GRID internal IDs");
        assert_eq!(
            actual_grid_internal_ids,
            &grid_internal_ids.into_iter().map(Some).collect::<Vec<_>>()
        );
        assert!((quality.aspect_ratio - 2.0).abs() < 1e-12);
        assert!(quality.warpage.unwrap().abs() < 1e-12);
        assert!(quality.skew.abs() < 1e-10);
        assert!((quality.min_angle - 90.0).abs() < 1e-10);
        assert!((quality.max_angle - 90.0).abs() < 1e-10);
    }

    #[test]
    fn omits_quality_when_grid_coordinates_are_not_in_the_basic_frame() {
        let mut items = parse_file_items(
            "model",
            Path::new("model.fem"),
            concat!(
                "GRID    1       1       0.0     0.0     0.0\n",
                "GRID    2       1       1.0     0.0     0.0\n",
                "GRID    3       1       0.0     1.0     0.0\n",
                "CTRIA3  10      2       1       2       3"
            ),
        );
        let model = Model {
            id: "model".to_string(),
            name: "model".to_string(),
            root_file_id: "model".to_string(),
            file_ids: vec!["model".to_string()],
            solver: SolverKind::OptiStruct,
        };

        populate_element_data(&[model], &mut items);

        assert!(items.iter().any(|item| matches!(
            item,
            OptiStructItem::Card(card) if card.card_name == "CTRIA3" && card.quality.is_none()
        )));
    }

    #[test]
    fn calculates_quality_for_shells_using_compact_exponent_grid_coordinates() {
        let mut items = parse_file_items(
            "model",
            Path::new("model.fem"),
            &[
                short_card("GRID", &["24", "", "0.0", "0.7", "0.0"]),
                short_card("GRID", &["25", "", "3.9808-2", "0.5676883", "0.0"]),
                short_card("GRID", &["26", "", "0.0", "0.5", "0.0"]),
                short_card("GRID", &["46", "", "0.1785714", "0.5666667", "0.0"]),
                short_card("GRID", &["48", "", "0.1964286", "0.675", "0.0"]),
                short_card("GRID", &["55", "", "0.1507374", "0.3856645", "0.0"]),
                short_card("CTRIA3", &["44", "0", "25", "46", "48"]),
                short_card("CTRIA3", &["45", "0", "48", "24", "25"]),
                short_card("CQUAD4", &["34", "0", "26", "55", "46", "25"]),
            ]
            .join("\n"),
        );
        let model = Model {
            id: "model".to_string(),
            name: "model".to_string(),
            root_file_id: "model".to_string(),
            file_ids: vec!["model".to_string()],
            solver: SolverKind::OptiStruct,
        };

        populate_element_data(&[model], &mut items);

        let quality_shell_count = items
            .iter()
            .filter(|item| {
                matches!(
                    item,
                    OptiStructItem::Card(card)
                        if matches!(card.card_name.as_str(), "CTRIA3" | "CQUAD4")
                            && card.quality.is_some()
                )
            })
            .count();
        assert_eq!(quality_shell_count, 3);
    }

    #[test]
    fn computes_triangle_aspect_and_skew_from_triangle_ideal_angle() {
        let mut items = parse_file_items(
            "model",
            Path::new("model.fem"),
            concat!(
                "GRID    1       0       0.0     0.0     0.0\n",
                "GRID    2       0       1.0     0.0     0.0\n",
                "GRID    3       0       0.0     1.0     0.0\n",
                "CTRIA3  10      2       1       2       3"
            ),
        );
        let model = Model {
            id: "model".to_string(),
            name: "model".to_string(),
            root_file_id: "model".to_string(),
            file_ids: vec!["model".to_string()],
            solver: SolverKind::OptiStruct,
        };

        populate_element_data(&[model], &mut items);

        let quality = items
            .iter()
            .find_map(|item| match item {
                OptiStructItem::Card(card) if card.card_name == "CTRIA3" => card.quality.as_ref(),
                _ => None,
            })
            .expect("quality should be calculated for the triangle");
        assert!((quality.aspect_ratio - 2.0).abs() < 1e-10);
        assert!(quality.warpage.is_none());
        assert!((quality.skew - 30.0).abs() < 1e-8);
        assert!((quality.min_angle - 45.0).abs() < 1e-8);
        assert!((quality.max_angle - 90.0).abs() < 1e-8);
        assert_eq!(quality.jacobian, 1.0);
        assert_eq!(quality.chordal_deviation, 0.0);
        assert_eq!(quality.taper, 0.0);
    }

    #[test]
    fn computes_quad_jacobian_taper_and_chordal_proxy() {
        let trapezoid = super::quad_quality([
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [1.5, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ])
        .expect("trapezoid quality should be calculable");
        assert!((trapezoid.jacobian - (6.0 / 7.0)).abs() < 1e-12);
        assert!((trapezoid.taper - (1.0 / 7.0)).abs() < 1e-12);
        assert!((trapezoid.skew - 26.56505117707799).abs() < 1e-10);
        assert_eq!(trapezoid.chordal_deviation, 0.0);

        let warped_quad = super::quad_quality([
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [2.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
        ])
        .expect("warped quad quality should be calculable");
        assert!(warped_quad.chordal_deviation > 0.0);
    }

    #[test]
    fn parses_rbe3_weight_and_um_grid_groups() {
        let fields = [
            "1.0", "123", "2", "3", "2.0", "456", "4", "5", "UM", "7", "123",
        ]
        .map(str::to_string);

        assert_eq!(
            super::parse_rbe3_grid_ids(&fields),
            Some(vec![2, 3, 4, 5, 7])
        );
    }

    #[test]
    fn resolves_cbush_and_rbe2_grid_internal_ids() {
        let mut items = crate::optistruct::parse_file_items(
            "model",
            Path::new("model.fem"),
            concat!(
                "GRID    1       0       0.0     0.0     0.0\n",
                "GRID    2       0       1.0     0.0     0.0\n",
                "GRID    3       0       0.0     1.0     0.0\n",
                "CBUSH   20      1       1       2       3\n",
                "RBE2    21      1       123     2       3"
            ),
        );
        let model = Model {
            id: "model".to_string(),
            name: "model".to_string(),
            root_file_id: "model".to_string(),
            file_ids: vec!["model".to_string()],
            solver: SolverKind::OptiStruct,
        };
        let grid_item_ids = items
            .iter()
            .filter_map(|item| match item {
                OptiStructItem::Card(card) if matches!(&card.kind, OptiStructCardKind::Grid(_)) => {
                    Some(card.id.clone())
                }
                _ => None,
            })
            .collect::<Vec<_>>();

        populate_element_data(&[model], &mut items);

        let actual = items
            .iter()
            .filter_map(|item| match item {
                OptiStructItem::Card(card)
                    if matches!(
                        &card.kind,
                        OptiStructCardKind::Cbush(_) | OptiStructCardKind::Rbe2(_)
                    ) =>
                {
                    card.grid_internal_ids.clone()
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(actual.len(), 2);
        assert_eq!(
            actual[0],
            grid_item_ids[..3]
                .iter()
                .cloned()
                .map(Some)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            actual[1],
            grid_item_ids[..3]
                .iter()
                .cloned()
                .map(Some)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn resolves_rbe3_reference_and_member_grid_internal_ids() {
        let rbe3 = short_card(
            "RBE3",
            &[
                "30", "", "1", "123", "1.0", "123", "2", "3", "2.0", "456", "4", "5", "UM", "7",
                "123",
            ],
        );
        let mut source = String::new();
        for id in [1, 2, 3, 4, 5, 7] {
            source.push_str(&format!("GRID    {id:<8}0       0.0     0.0     0.0\n"));
        }
        source.push_str(&rbe3);
        let mut items = parse_file_items("model", Path::new("model.fem"), &source);
        let model = Model {
            id: "model".to_string(),
            name: "model".to_string(),
            root_file_id: "model".to_string(),
            file_ids: vec!["model".to_string()],
            solver: SolverKind::OptiStruct,
        };
        let grid_ids = items
            .iter()
            .filter_map(|item| match item {
                OptiStructItem::Card(card) => match &card.kind {
                    OptiStructCardKind::Grid(grid) => {
                        Some((grid.id.expect("grid ID"), card.id.clone()))
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>();

        populate_element_data(&[model], &mut items);

        let internal_ids = items
            .iter()
            .find_map(|item| match item {
                OptiStructItem::Card(card) if card.card_name == "RBE3" => {
                    card.grid_internal_ids.as_ref()
                }
                _ => None,
            })
            .expect("RBE3 should expose resolved GRID internal IDs");
        let expected = [1, 2, 3, 4, 5, 7]
            .map(|id| Some(grid_ids[&id].clone()))
            .to_vec();
        assert_eq!(internal_ids, &expected);
    }
}
