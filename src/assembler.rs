use crate::dependency::DependencyGraph;
use crate::ids::stable_id;
use crate::model::{
    FileCategory, HyperMeshCommentFields, Model, ModelContent, OptiStructCardCount,
    OptiStructCardKind, OptiStructCollector, OptiStructCollectorQuality, OptiStructItem,
    OptiStructModelSummary, SCHEMA_VERSION, SolverKind,
};
use crate::optistruct::hmmove_element_fields_with_lines;
use crate::quality::populate_element_data;
use crate::scanner::ScanResult;
use std::collections::{BTreeSet, HashMap, HashSet};

pub trait ModelAssembler {
    fn assemble(&self, scan_result: &ScanResult, graph: &DependencyGraph) -> ModelContent;
}

#[derive(Debug, Default)]
pub struct DefaultModelAssembler;

impl ModelAssembler for DefaultModelAssembler {
    fn assemble(&self, scan_result: &ScanResult, graph: &DependencyGraph) -> ModelContent {
        let mut incoming = HashMap::<String, usize>::new();
        let mut adjacency = HashMap::<String, Vec<String>>::new();
        let mut id_to_solver = HashMap::<String, SolverKind>::new();
        let mut id_to_name = HashMap::<String, String>::new();
        let model_files: Vec<_> = graph
            .files
            .iter()
            .filter(|file| file.category == FileCategory::Model)
            .collect();

        for file in &model_files {
            incoming.entry(file.id.clone()).or_insert(0);
            adjacency.entry(file.id.clone()).or_default();
            id_to_solver.insert(file.id.clone(), file.solver_hint.clone());
            id_to_name.insert(file.id.clone(), file.name.clone());
        }

        for edge in &graph.edges {
            if incoming.contains_key(&edge.from_file_id) && incoming.contains_key(&edge.to_file_id)
            {
                *incoming.entry(edge.to_file_id.clone()).or_insert(0) += 1;
                adjacency
                    .entry(edge.from_file_id.clone())
                    .or_default()
                    .push(edge.to_file_id.clone());
            }
        }

        let mut roots: Vec<String> = incoming
            .iter()
            .filter_map(|(file_id, count)| {
                if *count == 0 {
                    Some(file_id.clone())
                } else {
                    None
                }
            })
            .collect();

        if roots.is_empty() {
            roots = model_files.iter().map(|file| file.id.clone()).collect();
        }

        roots.sort();
        roots.dedup();

        let mut models = Vec::new();

        for root_file_id in roots {
            let mut visited = HashSet::new();
            let mut stack = vec![root_file_id.clone()];

            while let Some(current) = stack.pop() {
                if !visited.insert(current.clone()) {
                    continue;
                }

                if let Some(neighbors) = adjacency.get(&current) {
                    for next in neighbors {
                        stack.push(next.clone());
                    }
                }
            }

            let mut file_ids: Vec<String> = visited.into_iter().collect();
            file_ids.sort();

            let solver = select_solver(&file_ids, &id_to_solver);
            let model_index = models.len() + 1;
            let root_name = id_to_name
                .get(&root_file_id)
                .cloned()
                .unwrap_or_else(|| format!("model_{model_index}"));
            let model_source = format!("{}|{}", root_file_id, file_ids.join("|"));

            models.push(Model {
                id: stable_id("model", &model_source),
                name: root_name,
                root_file_id,
                file_ids,
                solver,
            });
        }

        let mut optistruct_items = graph.optistruct_items.clone();
        populate_element_data(&models, &mut optistruct_items);
        let optistruct_model_summaries =
            build_optistruct_model_summaries(&models, &graph.optistruct_file_summaries);
        let optistruct_collectors = build_optistruct_collectors(&models, &optistruct_items);

        ModelContent {
            schema_version: SCHEMA_VERSION.to_string(),
            root_directory: scan_result.root_directory.clone(),
            directories: scan_result.directories.clone(),
            files: graph.files.clone(),
            dependencies: graph.edges.clone(),
            unresolved_references: graph.unresolved_references.clone(),
            optistruct_items,
            optistruct_collectors,
            optistruct_file_summaries: graph.optistruct_file_summaries.clone(),
            optistruct_model_summaries,
            models,
        }
    }
}

#[derive(Debug, Clone)]
struct ElementIdRange {
    start: i64,
    end: i64,
    population_lines: Vec<usize>,
}

struct CollectorBuilder {
    collector_id: String,
    name: String,
    location: crate::model::OptiStructLocation,
    element_ranges: Vec<ElementIdRange>,
    line_instance: Vec<usize>,
}

fn build_optistruct_collectors(
    models: &[Model],
    items: &[OptiStructItem],
) -> Vec<OptiStructCollector> {
    let items_by_id = items
        .iter()
        .map(|item| (optistruct_item_id(item), item))
        .collect::<HashMap<_, _>>();
    let mut collectors = Vec::new();

    for model in models {
        let model_file_ids: HashSet<&str> = model.file_ids.iter().map(String::as_str).collect();
        let model_items = items
            .iter()
            .filter(|item| model_file_ids.contains(optistruct_item_file_id(item)))
            .collect::<Vec<_>>();
        let mut collector_indices = HashMap::<String, usize>::new();
        let mut model_collectors = Vec::<CollectorBuilder>::new();

        for item in &model_items {
            let OptiStructItem::Comment(comment) = item else {
                continue;
            };
            let crate::model::OptiStructCommentKind::HyperMeshComment {
                fields: HyperMeshCommentFields::HMName(fields),
                ..
            } = &comment.kind
            else {
                continue;
            };
            if !fields
                .entity_type
                .as_deref()
                .is_some_and(|entity_type| entity_type.eq_ignore_ascii_case("COMP"))
            {
                continue;
            }
            let Some(collector_id) = fields.id.as_ref() else {
                continue;
            };
            if collector_indices.contains_key(collector_id) {
                continue;
            }
            let index = model_collectors.len();
            collector_indices.insert(collector_id.clone(), index);
            model_collectors.push(CollectorBuilder {
                collector_id: collector_id.clone(),
                name: fields.name.clone().unwrap_or_default(),
                location: comment.location.clone(),
                element_ranges: Vec::new(),
                line_instance: Vec::new(),
            });
        }

        for item in &model_items {
            let OptiStructItem::Comment(comment) = item else {
                continue;
            };
            let crate::model::OptiStructCommentKind::HyperMeshComment {
                fields: HyperMeshCommentFields::HMMove(fields),
                ..
            } = &comment.kind
            else {
                continue;
            };
            let Some(collector_id) = fields.collector_id.as_ref() else {
                continue;
            };
            let Some(index) = collector_indices.get(collector_id).copied() else {
                continue;
            };
            model_collectors[index]
                .line_instance
                .push(comment.location.start_line);
            model_collectors[index]
                .element_ranges
                .extend(parse_hmmove_element_ranges(
                    &hmmove_element_fields_with_lines(&comment.text, comment.location.start_line),
                ));
        }

        let mut element_cards = model_items
            .iter()
            .enumerate()
            .filter_map(|(ordinal, item)| match item {
                OptiStructItem::Card(card) => optistruct_component_element_id(&card.kind)
                    .map(|id| (id, ordinal, card.id.as_str())),
                _ => None,
            })
            .collect::<Vec<_>>();
        element_cards.sort_unstable_by_key(|(id, ordinal, _)| (*id, *ordinal));

        for builder in model_collectors {
            let mut indexed_item_ids = Vec::new();
            let mut line_population = BTreeSet::new();
            for range in builder.element_ranges {
                let start_index = element_cards.partition_point(|(id, _, _)| *id < range.start);
                let mut matched_element = false;
                for (_, ordinal, item_id) in element_cards[start_index..]
                    .iter()
                    .take_while(|(id, _, _)| *id <= range.end)
                {
                    indexed_item_ids.push((*ordinal, (*item_id).to_string()));
                    matched_element = true;
                }
                if matched_element {
                    line_population.extend(range.population_lines);
                }
            }
            indexed_item_ids.sort_unstable_by_key(|(ordinal, _)| *ordinal);
            indexed_item_ids.dedup_by_key(|(ordinal, _)| *ordinal);
            let item_ids = indexed_item_ids
                .into_iter()
                .map(|(_, item_id)| item_id)
                .collect::<Vec<_>>();
            let quality = aggregate_collector_quality(&item_ids, &items_by_id);

            collectors.push(OptiStructCollector {
                id: stable_id(
                    "oscollector",
                    &format!("{}|COMP|{}", model.id, builder.collector_id),
                ),
                model_id: model.id.clone(),
                collector_type: "COMP".to_string(),
                collector_id: builder.collector_id,
                name: builder.name,
                file_id: builder.location.file_id,
                file_name: builder.location.file_name,
                file_path: builder.location.file_path,
                line_definition: builder.location.start_line,
                line_instance: builder.line_instance,
                line_population: line_population.into_iter().collect(),
                item_ids,
                quality,
            });
        }
    }

    collectors
}

fn aggregate_collector_quality(
    item_ids: &[String],
    items_by_id: &HashMap<&str, &OptiStructItem>,
) -> Option<OptiStructCollectorQuality> {
    let mut quality_summary: Option<OptiStructCollectorQuality> = None;
    let mut triangle_item_count = 0usize;
    let mut quad_item_count = 0usize;

    for item_id in item_ids {
        let Some(OptiStructItem::Card(card)) = items_by_id.get(item_id.as_str()).copied() else {
            continue;
        };
        let card_name = card.card_name.to_ascii_uppercase();
        if card_name.starts_with("CTRIA") {
            triangle_item_count += 1;
        } else if card_name.starts_with("CQUAD") {
            quad_item_count += 1;
        }
        let Some(quality) = card.quality.as_ref() else {
            continue;
        };

        if let Some(summary) = &mut quality_summary {
            summary.aspect_ratio = summary.aspect_ratio.max(quality.aspect_ratio);
            summary.chordal_deviation = summary.chordal_deviation.max(quality.chordal_deviation);
            summary.jacobian = summary.jacobian.min(quality.jacobian);
            summary.taper = summary.taper.max(quality.taper);
            summary.warpage = match (summary.warpage, quality.warpage) {
                (Some(previous), Some(current)) => Some(previous.max(current)),
                (None, Some(current)) => Some(current),
                (previous, None) => previous,
            };
            summary.skew = summary.skew.max(quality.skew);
            summary.min_angle = summary.min_angle.min(quality.min_angle);
            summary.max_angle = summary.max_angle.max(quality.max_angle);
        } else {
            quality_summary = Some(OptiStructCollectorQuality {
                aspect_ratio: quality.aspect_ratio,
                chordal_deviation: quality.chordal_deviation,
                jacobian: quality.jacobian,
                taper: quality.taper,
                warpage: quality.warpage,
                skew: quality.skew,
                min_angle: quality.min_angle,
                max_angle: quality.max_angle,
                percentage_of_tria: 0.0,
            });
        }
    }

    let mut quality_summary = quality_summary?;
    let triangle_and_quad_count = triangle_item_count + quad_item_count;
    quality_summary.percentage_of_tria = if triangle_and_quad_count == 0 {
        0.0
    } else {
        triangle_item_count as f64 * 100.0 / triangle_and_quad_count as f64
    };
    Some(quality_summary)
}

fn optistruct_item_id(item: &OptiStructItem) -> &str {
    match item {
        OptiStructItem::Comment(comment) => &comment.id,
        OptiStructItem::Text(text) => &text.id,
        OptiStructItem::Card(card) => &card.id,
    }
}

fn optistruct_item_file_id(item: &OptiStructItem) -> &str {
    match item {
        OptiStructItem::Comment(comment) => &comment.location.file_id,
        OptiStructItem::Text(text) => &text.location.file_id,
        OptiStructItem::Card(card) => &card.location.file_id,
    }
}

fn optistruct_component_element_id(kind: &OptiStructCardKind) -> Option<i64> {
    match kind {
        OptiStructCardKind::Cquad4(card) => card.id,
        OptiStructCardKind::Ctria3(card) => card.id,
        OptiStructCardKind::Cbush(card) => card.eid,
        OptiStructCardKind::Rbe2(card) => card.eid,
        OptiStructCardKind::Rbe3(card) => card.eid,
        _ => None,
    }
}

fn parse_hmmove_element_ranges(fields: &[(String, usize)]) -> Vec<ElementIdRange> {
    let mut ranges = Vec::new();
    let mut index = 0;

    while index < fields.len() {
        let (value, value_line) = &fields[index];
        let value = value.trim();
        let upper = value.to_ascii_uppercase();
        if let Some((start_text, end_text)) = upper.split_once("THRU") {
            let Some(start) = start_text.trim().parse::<i64>().ok() else {
                index += 1;
                continue;
            };
            let end = if end_text.trim().is_empty() {
                index += 1;
                fields
                    .get(index)
                    .and_then(|(value, _)| value.trim().parse::<i64>().ok())
            } else {
                end_text.trim().parse::<i64>().ok()
            };
            if let Some(end) = end
                && start <= end
            {
                let mut population_lines = vec![*value_line];
                if end_text.trim().is_empty()
                    && let Some((_, end_line)) = fields.get(index)
                    && !population_lines.contains(end_line)
                {
                    population_lines.push(*end_line);
                }
                ranges.push(ElementIdRange {
                    start,
                    end,
                    population_lines,
                });
            }
            index += 1;
            continue;
        }

        let Some(start) = value.parse::<i64>().ok() else {
            index += 1;
            continue;
        };
        if fields
            .get(index + 1)
            .is_some_and(|(next, _)| next.trim().eq_ignore_ascii_case("THRU"))
        {
            let end = fields
                .get(index + 2)
                .and_then(|(end, _)| end.trim().parse::<i64>().ok());
            if let Some(end) = end
                && start <= end
            {
                let mut population_lines = vec![*value_line];
                for (_, source_line) in &fields[index + 1..=index + 2] {
                    if !population_lines.contains(source_line) {
                        population_lines.push(*source_line);
                    }
                }
                ranges.push(ElementIdRange {
                    start,
                    end,
                    population_lines,
                });
            }
            index += 3;
        } else {
            ranges.push(ElementIdRange {
                start,
                end: start,
                population_lines: vec![*value_line],
            });
            index += 1;
        }
    }

    ranges
}

fn select_solver(file_ids: &[String], id_to_solver: &HashMap<String, SolverKind>) -> SolverKind {
    let mut detected: Option<SolverKind> = None;

    for file_id in file_ids {
        if let Some(kind) = id_to_solver.get(file_id) {
            match kind {
                SolverKind::Unknown => {}
                _ => match &detected {
                    None => detected = Some(kind.clone()),
                    Some(previous) if previous == kind => {}
                    Some(_) => return SolverKind::Unknown,
                },
            }
        }
    }

    detected.unwrap_or(SolverKind::Unknown)
}

fn build_optistruct_model_summaries(
    models: &[Model],
    file_summaries: &[crate::model::OptiStructFileSummary],
) -> Vec<OptiStructModelSummary> {
    let summary_by_file_id = file_summaries
        .iter()
        .map(|summary| (summary.file_id.as_str(), summary))
        .collect::<HashMap<_, _>>();

    let mut model_summaries = Vec::new();
    for model in models {
        let mut total_non_empty_lines = 0usize;
        let mut covered_non_empty_lines = 0usize;
        let mut total_items = 0usize;
        let mut comment_items = 0usize;
        let mut hypermesh_comment_items = 0usize;
        let mut text_items = 0usize;
        let mut card_items = 0usize;
        let mut card_counts = HashMap::<String, usize>::new();

        for file_id in &model.file_ids {
            let Some(summary) = summary_by_file_id.get(file_id.as_str()) else {
                continue;
            };
            total_non_empty_lines += summary.total_non_empty_lines;
            covered_non_empty_lines += summary.covered_non_empty_lines;
            total_items += summary.total_items;
            comment_items += summary.comment_items;
            hypermesh_comment_items += summary.hypermesh_comment_items;
            text_items += summary.text_items;
            card_items += summary.card_items;
            for entry in &summary.card_counts {
                *card_counts.entry(entry.card_name.clone()).or_insert(0) += entry.count;
            }
        }

        let mut card_counts = card_counts
            .into_iter()
            .map(|(card_name, count)| OptiStructCardCount { card_name, count })
            .collect::<Vec<_>>();
        card_counts.sort_by(|left, right| left.card_name.cmp(&right.card_name));

        model_summaries.push(OptiStructModelSummary {
            model_id: model.id.clone(),
            model_name: model.name.clone(),
            total_non_empty_lines,
            covered_non_empty_lines,
            line_coverage_ok: total_non_empty_lines == covered_non_empty_lines,
            total_items,
            comment_items,
            hypermesh_comment_items,
            text_items,
            card_items,
            card_counts,
        });
    }
    model_summaries
}

#[cfg(test)]
mod tests {
    use super::{build_optistruct_collectors, parse_hmmove_element_ranges};
    use crate::model::{ElementQuality, Model, OptiStructCardKind, OptiStructItem, SolverKind};
    use crate::optistruct::{hmmove_element_fields_with_lines, parse_file_items};
    use std::path::Path;

    #[test]
    fn collector_quality_aggregates_worst_values_from_quality_items() {
        let mut items = parse_file_items(
            "file-1",
            Path::new("model.fem"),
            concat!(
                "$HMNAME COMP 1\"component\" MAIN\n",
                "$HMMOVE        1\n",
                "$            10THRU         12\n",
                "CTRIA3  10      1       1       2       3\n",
                "CQUAD4  11      1       1       2       3       4\n",
                "CTRIA3  12      1       1       2       3\n"
            ),
        );
        for item in &mut items {
            let OptiStructItem::Card(card) = item else {
                continue;
            };
            card.quality = match &card.kind {
                OptiStructCardKind::Ctria3(tria) if tria.id == Some(10) => Some(ElementQuality {
                    aspect_ratio: 2.0,
                    chordal_deviation: 0.1,
                    jacobian: 0.8,
                    taper: 0.1,
                    warpage: None,
                    skew: 12.0,
                    min_angle: 40.0,
                    max_angle: 100.0,
                }),
                OptiStructCardKind::Cquad4(quad) if quad.id == Some(11) => Some(ElementQuality {
                    aspect_ratio: 3.0,
                    chordal_deviation: 0.3,
                    jacobian: 0.6,
                    taper: 0.4,
                    warpage: Some(15.0),
                    skew: 20.0,
                    min_angle: 30.0,
                    max_angle: 110.0,
                }),
                _ => None,
            };
        }

        let models = [Model {
            id: "model-1".to_string(),
            name: "model".to_string(),
            root_file_id: "file-1".to_string(),
            file_ids: vec!["file-1".to_string()],
            solver: SolverKind::OptiStruct,
        }];
        let collectors = build_optistruct_collectors(&models, &items);
        assert_eq!(collectors.len(), 1);
        assert_eq!(collectors[0].item_ids.len(), 3);

        let quality = collectors[0]
            .quality
            .as_ref()
            .expect("collector should aggregate the two items with quality");
        assert_eq!(quality.aspect_ratio, 3.0);
        assert_eq!(quality.chordal_deviation, 0.3);
        assert_eq!(quality.jacobian, 0.6);
        assert_eq!(quality.taper, 0.4);
        assert_eq!(quality.warpage, Some(15.0));
        assert_eq!(quality.skew, 20.0);
        assert_eq!(quality.min_angle, 30.0);
        assert_eq!(quality.max_angle, 110.0);
        assert!((quality.percentage_of_tria - 200.0 / 3.0).abs() < 1e-10);
    }

    #[test]
    fn hmmove_element_ranges_keep_their_source_lines() {
        let fields = hmmove_element_fields_with_lines(
            "$HMMOVE        4\n$            601THRU         604",
            724,
        );
        let ranges = parse_hmmove_element_ranges(&fields);
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0].start, 601);
        assert_eq!(ranges[0].end, 604);
        assert_eq!(ranges[0].population_lines, vec![725]);

        let fields = hmmove_element_fields_with_lines("$HMMOVE 4 601\n$       THRU 604", 724);
        let ranges = parse_hmmove_element_ranges(&fields);
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0].population_lines, vec![724, 725]);
    }
}
