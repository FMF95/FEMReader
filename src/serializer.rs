use crate::model::{
    BeginBulkCard, CbushCard, Cquad4Card, Ctria3Card, DependencyEdge, ElementQuality, EndDataCard,
    FileCategory, FileNode, ForceCard, GridCard, HMDPrpCommentFields, HMMoveCommentFields,
    HMNameCommentFields, HWColorCommentFields, HyperMeshCommentFields, IncludeCard, Mat1Card,
    Model, ModelContent, MomentCard, OptiStructCardCount, OptiStructCardItem, OptiStructCardKind,
    OptiStructCollector, OptiStructCollectorQuality, OptiStructCommentItem, OptiStructCommentKind,
    OptiStructFileSummary, OptiStructItem, OptiStructLocation, OptiStructModelSummary,
    OptiStructTextItem, PbushCard, PshellCard, Rbe2Card, Rbe3Card, SolverKind, UnknownCard,
    UnresolvedReference,
};

pub trait Serializer {
    fn serialize(&self, content: &ModelContent, pretty: bool) -> String;
}

#[derive(Debug, Default)]
pub struct JsonSerializer;

impl Serializer for JsonSerializer {
    fn serialize(&self, content: &ModelContent, pretty: bool) -> String {
        if pretty {
            serialize_pretty(content)
        } else {
            serialize_compact(content)
        }
    }
}

// Contract marker used by tests to force an explicit schema-version review when JSON shape changes.
#[cfg(test)]
const SCHEMA_CONTRACT_MARKER: &str = concat!(
    "card-text-key:text|begin-bulk:no-fields|enddata:no-fields|id-keyed-objects|optistruct-collectors:COMP-HMMOVE-source-lines|",
    "card-counts:object|unresolved-reference-entities|optistruct-card-quality:CQUAD4-CTRIA3|grid-internal-ids:element-connectivity|",
    "element-quality:center-normalized-jacobian|grid-compact-exponents|collector-quality:worst-item-checks-percentage-of-shell-members|id-keyed-collections:source-order|alphabetical-json-fields"
);

#[cfg(test)]
fn schema_contract_marker() -> &'static str {
    SCHEMA_CONTRACT_MARKER
}

fn serialize_compact(content: &ModelContent) -> String {
    let directories = serialize_json_object_in_order(
        content
            .directories
            .iter()
            .map(|dir| {
                (
                    dir.id.clone(),
                    serialize_json_object(vec![
                        ("id".to_string(), serialize_json_string(&dir.id)),
                        ("name".to_string(), serialize_json_string(&dir.name)),
                        (
                            "path".to_string(),
                            serialize_json_string(&dir.path.display().to_string()),
                        ),
                    ]),
                )
            })
            .collect(),
    );
    let files = serialize_json_object_in_order(
        content
            .files
            .iter()
            .map(|file| (file.id.clone(), serialize_file_compact(file)))
            .collect(),
    );
    let dependencies = serialize_json_object_in_order(
        content
            .dependencies
            .iter()
            .map(|dependency| (dependency.id.clone(), serialize_dep_compact(dependency)))
            .collect(),
    );
    let unresolved_references = serialize_json_object_in_order(
        content
            .unresolved_references
            .iter()
            .map(|reference| {
                (
                    reference.id.clone(),
                    serialize_unresolved_reference_compact(reference),
                )
            })
            .collect(),
    );
    let optistruct_items = serialize_json_object_in_order(
        content
            .optistruct_items
            .iter()
            .map(|item| {
                (
                    optistruct_item_id(item).to_string(),
                    serialize_optistruct_item_compact(item),
                )
            })
            .collect(),
    );
    let optistruct_collectors = serialize_json_object_in_order(
        content
            .optistruct_collectors
            .iter()
            .map(|collector| {
                (
                    collector.id.clone(),
                    serialize_optistruct_collector_compact(collector),
                )
            })
            .collect(),
    );
    let optistruct_file_summaries = serialize_json_object_in_order(
        content
            .optistruct_file_summaries
            .iter()
            .map(|summary| {
                (
                    summary.file_id.clone(),
                    serialize_optistruct_file_summary_compact(summary),
                )
            })
            .collect(),
    );
    let optistruct_model_summaries = serialize_json_object_in_order(
        content
            .optistruct_model_summaries
            .iter()
            .map(|summary| {
                (
                    summary.model_id.clone(),
                    serialize_optistruct_model_summary_compact(summary),
                )
            })
            .collect(),
    );
    let models = serialize_json_object_in_order(
        content
            .models
            .iter()
            .map(|model| (model.id.clone(), serialize_model_compact(model)))
            .collect(),
    );

    serialize_json_object(vec![
        ("dependencies".to_string(), dependencies),
        ("directories".to_string(), directories),
        ("files".to_string(), files),
        ("json_guide".to_string(), serialize_json_guide_compact()),
        ("models".to_string(), models),
        ("optistruct_collectors".to_string(), optistruct_collectors),
        (
            "optistruct_file_summaries".to_string(),
            optistruct_file_summaries,
        ),
        ("optistruct_items".to_string(), optistruct_items),
        (
            "optistruct_model_summaries".to_string(),
            optistruct_model_summaries,
        ),
        (
            "root_directory".to_string(),
            serialize_json_string(&content.root_directory.display().to_string()),
        ),
        (
            "schema_version".to_string(),
            serialize_json_string(&content.schema_version),
        ),
        ("unresolved_references".to_string(), unresolved_references),
    ])
}

fn serialize_json_object(mut fields: Vec<(String, String)>) -> String {
    fields.sort_by(|left, right| left.0.cmp(&right.0));
    serialize_json_object_in_order(fields)
}

fn serialize_json_object_in_order(fields: Vec<(String, String)>) -> String {
    let fields = fields
        .into_iter()
        .map(|(key, value)| format!("{}:{value}", serialize_json_string(&key)))
        .collect::<Vec<_>>()
        .join(",");
    format!("{{{fields}}}")
}

fn serialize_json_string(value: &str) -> String {
    format!("\"{}\"", escape(value))
}

fn optistruct_item_id(item: &OptiStructItem) -> &str {
    match item {
        OptiStructItem::Comment(comment) => &comment.id,
        OptiStructItem::Text(text) => &text.id,
        OptiStructItem::Card(card) => &card.id,
    }
}

fn serialize_optistruct_item_compact(item: &OptiStructItem) -> String {
    match item {
        OptiStructItem::Comment(comment) => serialize_optistruct_comment_compact(comment),
        OptiStructItem::Text(text) => serialize_optistruct_text_compact(text),
        OptiStructItem::Card(card) => serialize_optistruct_card_compact(card),
    }
}

fn serialize_optistruct_collector_compact(collector: &OptiStructCollector) -> String {
    let mut fields = vec![
        (
            "collector_id".to_string(),
            serialize_json_string(&collector.collector_id),
        ),
        (
            "collector_type".to_string(),
            serialize_json_string(&collector.collector_type),
        ),
        (
            "file_id".to_string(),
            serialize_json_string(&collector.file_id),
        ),
        (
            "file_name".to_string(),
            serialize_json_string(&collector.file_name),
        ),
        (
            "file_path".to_string(),
            serialize_json_string(&collector.file_path.display().to_string()),
        ),
        ("id".to_string(), serialize_json_string(&collector.id)),
        (
            "item_ids".to_string(),
            serialize_string_array(&collector.item_ids),
        ),
        (
            "line_definition".to_string(),
            collector.line_definition.to_string(),
        ),
        (
            "line_instance".to_string(),
            serialize_usize_array(&collector.line_instance),
        ),
        (
            "line_population".to_string(),
            serialize_usize_array(&collector.line_population),
        ),
        (
            "model_id".to_string(),
            serialize_json_string(&collector.model_id),
        ),
        ("name".to_string(), serialize_json_string(&collector.name)),
    ];
    if let Some(quality) = &collector.quality {
        fields.push((
            "quality".to_string(),
            serialize_optistruct_collector_quality(quality),
        ));
    }
    serialize_json_object(fields)
}

fn serialize_optistruct_collector_quality(quality: &OptiStructCollectorQuality) -> String {
    let mut fields = vec![
        ("aspect_ratio".to_string(), quality.aspect_ratio.to_string()),
        (
            "chordal_deviation".to_string(),
            quality.chordal_deviation.to_string(),
        ),
        ("jacobian".to_string(), quality.jacobian.to_string()),
        ("max_angle".to_string(), quality.max_angle.to_string()),
        ("min_angle".to_string(), quality.min_angle.to_string()),
        (
            "percentage_of_tria".to_string(),
            quality.percentage_of_tria.to_string(),
        ),
        ("skew".to_string(), quality.skew.to_string()),
        ("taper".to_string(), quality.taper.to_string()),
    ];
    if let Some(warpage) = quality.warpage {
        fields.push(("warpage".to_string(), warpage.to_string()));
    }
    serialize_json_object(fields)
}

fn serialize_optistruct_comment_compact(comment: &OptiStructCommentItem) -> String {
    let (item_type, comment_kind, hypermesh_tag, hypermesh_fields) = match &comment.kind {
        OptiStructCommentKind::Comment => ("Comment", "Comment", None, None),
        OptiStructCommentKind::HyperMeshComment { tag, fields } => (
            "HyperMesh Comment",
            "HyperMeshComment",
            Some(tag.as_str()),
            Some(serialize_hypermesh_comment_fields(fields)),
        ),
    };

    serialize_json_object(vec![
        (
            "comment_kind".to_string(),
            serialize_json_string(comment_kind),
        ),
        (
            "hypermesh_fields".to_string(),
            hypermesh_fields.unwrap_or_else(|| "null".to_string()),
        ),
        (
            "hypermesh_tag".to_string(),
            serialize_opt_string(hypermesh_tag),
        ),
        ("id".to_string(), serialize_json_string(&comment.id)),
        (
            "location".to_string(),
            serialize_optistruct_location_compact(&comment.location),
        ),
        ("text".to_string(), serialize_json_string(&comment.text)),
        ("type".to_string(), serialize_json_string(item_type)),
    ])
}

fn serialize_optistruct_card_compact(card: &OptiStructCardItem) -> String {
    let mut fields = String::new();
    fields.push('[');
    for (index, field) in card.fields.iter().enumerate() {
        if index > 0 {
            fields.push(',');
        }
        fields.push_str(&format!("\"{}\"", escape(field)));
    }
    fields.push(']');

    let mut json_fields = vec![
        (
            "attributes".to_string(),
            serialize_optistruct_card_attributes(&card.kind),
        ),
        (
            "card_name".to_string(),
            serialize_json_string(&card.card_name),
        ),
        ("fields".to_string(), fields),
        ("id".to_string(), serialize_json_string(&card.id)),
        (
            "location".to_string(),
            serialize_optistruct_location_compact(&card.location),
        ),
        ("long_format".to_string(), card.long_format.to_string()),
        ("text".to_string(), serialize_json_string(&card.text)),
        ("type".to_string(), serialize_json_string("Card")),
    ];
    if let Some(internal_ids) = &card.grid_internal_ids {
        json_fields.push((
            "grid_internal_ids".to_string(),
            serialize_opt_string_array(internal_ids),
        ));
    }
    if let Some(quality) = &card.quality {
        json_fields.push(("quality".to_string(), serialize_element_quality(quality)));
    }
    serialize_json_object(json_fields)
}

fn serialize_element_quality(quality: &ElementQuality) -> String {
    let mut fields = vec![
        ("aspect_ratio".to_string(), quality.aspect_ratio.to_string()),
        (
            "chordal_deviation".to_string(),
            quality.chordal_deviation.to_string(),
        ),
        ("jacobian".to_string(), quality.jacobian.to_string()),
        ("max_angle".to_string(), quality.max_angle.to_string()),
        ("min_angle".to_string(), quality.min_angle.to_string()),
        ("skew".to_string(), quality.skew.to_string()),
        ("taper".to_string(), quality.taper.to_string()),
    ];
    if let Some(warpage) = quality.warpage {
        fields.push(("warpage".to_string(), warpage.to_string()));
    }
    serialize_json_object(fields)
}

fn serialize_optistruct_text_compact(text: &OptiStructTextItem) -> String {
    serialize_json_object(vec![
        ("id".to_string(), serialize_json_string(&text.id)),
        (
            "location".to_string(),
            serialize_optistruct_location_compact(&text.location),
        ),
        ("text".to_string(), serialize_json_string(&text.text)),
        ("type".to_string(), serialize_json_string("Text")),
    ])
}

fn serialize_optistruct_file_summary_compact(summary: &OptiStructFileSummary) -> String {
    serialize_json_object(vec![
        (
            "card_counts".to_string(),
            serialize_optistruct_card_counts(&summary.card_counts),
        ),
        ("card_items".to_string(), summary.card_items.to_string()),
        (
            "comment_items".to_string(),
            summary.comment_items.to_string(),
        ),
        (
            "covered_non_empty_lines".to_string(),
            summary.covered_non_empty_lines.to_string(),
        ),
        (
            "file_id".to_string(),
            serialize_json_string(&summary.file_id),
        ),
        (
            "file_name".to_string(),
            serialize_json_string(&summary.file_name),
        ),
        (
            "file_path".to_string(),
            serialize_json_string(&summary.file_path.display().to_string()),
        ),
        (
            "hypermesh_comment_items".to_string(),
            summary.hypermesh_comment_items.to_string(),
        ),
        ("id".to_string(), serialize_json_string(&summary.file_id)),
        (
            "line_coverage_ok".to_string(),
            summary.line_coverage_ok.to_string(),
        ),
        ("text_items".to_string(), summary.text_items.to_string()),
        ("total_items".to_string(), summary.total_items.to_string()),
        (
            "total_non_empty_lines".to_string(),
            summary.total_non_empty_lines.to_string(),
        ),
    ])
}

fn serialize_optistruct_card_counts(values: &[OptiStructCardCount]) -> String {
    serialize_json_object(
        values
            .iter()
            .map(|entry| (entry.card_name.clone(), entry.count.to_string()))
            .collect(),
    )
}

fn serialize_optistruct_model_summary_compact(summary: &OptiStructModelSummary) -> String {
    serialize_json_object(vec![
        (
            "card_counts".to_string(),
            serialize_optistruct_card_counts(&summary.card_counts),
        ),
        ("card_items".to_string(), summary.card_items.to_string()),
        (
            "comment_items".to_string(),
            summary.comment_items.to_string(),
        ),
        (
            "covered_non_empty_lines".to_string(),
            summary.covered_non_empty_lines.to_string(),
        ),
        (
            "hypermesh_comment_items".to_string(),
            summary.hypermesh_comment_items.to_string(),
        ),
        ("id".to_string(), serialize_json_string(&summary.model_id)),
        (
            "line_coverage_ok".to_string(),
            summary.line_coverage_ok.to_string(),
        ),
        (
            "model_id".to_string(),
            serialize_json_string(&summary.model_id),
        ),
        (
            "model_name".to_string(),
            serialize_json_string(&summary.model_name),
        ),
        ("text_items".to_string(), summary.text_items.to_string()),
        ("total_items".to_string(), summary.total_items.to_string()),
        (
            "total_non_empty_lines".to_string(),
            summary.total_non_empty_lines.to_string(),
        ),
    ])
}

fn serialize_hypermesh_comment_fields(fields: &HyperMeshCommentFields) -> String {
    match fields {
        HyperMeshCommentFields::HMName(HMNameCommentFields {
            entity_type,
            id,
            name,
            id_pool,
            raw_fields,
        }) => serialize_json_object(vec![
            (
                "entity_type".to_string(),
                serialize_opt_string(entity_type.as_deref()),
            ),
            ("id".to_string(), serialize_opt_string(id.as_deref())),
            (
                "id_pool".to_string(),
                serialize_opt_string(id_pool.as_deref()),
            ),
            ("kind".to_string(), serialize_json_string("HMNAME")),
            ("name".to_string(), serialize_opt_string(name.as_deref())),
            ("raw_fields".to_string(), serialize_string_array(raw_fields)),
        ]),
        HyperMeshCommentFields::HWColor(HWColorCommentFields {
            entity_type,
            id,
            color_id,
            raw_fields,
        }) => serialize_json_object(vec![
            (
                "color_id".to_string(),
                serialize_opt_string(color_id.as_deref()),
            ),
            (
                "entity_type".to_string(),
                serialize_opt_string(entity_type.as_deref()),
            ),
            ("id".to_string(), serialize_opt_string(id.as_deref())),
            ("kind".to_string(), serialize_json_string("HWCOLOR")),
            ("raw_fields".to_string(), serialize_string_array(raw_fields)),
        ]),
        HyperMeshCommentFields::HMMove(HMMoveCommentFields {
            collector_id,
            raw_fields,
        }) => serialize_json_object(vec![
            (
                "collector_id".to_string(),
                serialize_opt_string(collector_id.as_deref()),
            ),
            ("kind".to_string(), serialize_json_string("HMMOVE")),
            ("raw_fields".to_string(), serialize_string_array(raw_fields)),
        ]),
        HyperMeshCommentFields::HMDPrp(HMDPrpCommentFields {
            elements,
            ids,
            raw_fields,
        }) => serialize_json_object(vec![
            (
                "elements".to_string(),
                serialize_opt_string(elements.as_deref()),
            ),
            ("ids".to_string(), serialize_string_array(ids)),
            ("kind".to_string(), serialize_json_string("HMDPRP")),
            ("raw_fields".to_string(), serialize_string_array(raw_fields)),
        ]),
    }
}

fn serialize_optistruct_location_compact(location: &OptiStructLocation) -> String {
    serialize_json_object(vec![
        ("end_line".to_string(), location.end_line.to_string()),
        (
            "file_id".to_string(),
            serialize_json_string(&location.file_id),
        ),
        (
            "file_name".to_string(),
            serialize_json_string(&location.file_name),
        ),
        (
            "file_path".to_string(),
            serialize_json_string(&location.file_path.display().to_string()),
        ),
        ("ordinal".to_string(), location.ordinal.to_string()),
        ("start_line".to_string(), location.start_line.to_string()),
    ])
}

fn serialize_optistruct_card_attributes(kind: &OptiStructCardKind) -> String {
    match kind {
        OptiStructCardKind::Grid(card) => serialize_grid_card(card),
        OptiStructCardKind::Cquad4(card) => serialize_cquad4_card(card),
        OptiStructCardKind::Ctria3(card) => serialize_ctria3_card(card),
        OptiStructCardKind::Force(card) => serialize_force_card(card),
        OptiStructCardKind::Moment(card) => serialize_moment_card(card),
        OptiStructCardKind::Cbush(card) => serialize_cbush_card(card),
        OptiStructCardKind::Pbush(card) => serialize_pbush_card(card),
        OptiStructCardKind::Pshell(card) => serialize_pshell_card(card),
        OptiStructCardKind::Mat1(card) => serialize_mat1_card(card),
        OptiStructCardKind::Rbe2(card) => serialize_rbe2_card(card),
        OptiStructCardKind::Rbe3(card) => serialize_rbe3_card(card),
        OptiStructCardKind::Include(card) => serialize_include_card(card),
        OptiStructCardKind::BeginBulk(card) => serialize_begin_bulk_card(card),
        OptiStructCardKind::EndData(card) => serialize_enddata_card(card),
        OptiStructCardKind::Unknown(card) => serialize_unknown_card(card),
    }
}

fn serialize_json_guide_compact() -> String {
    "{\
\"card_field_templates\":{\
\"BEGIN BULK\":[],\
\"CBUSH\":[\"F1:card_name\",\"F2:eid\",\"F3:pid\",\"F4:ga\",\"F5:gb\",\"F6:g0/x1\",\"F7:x2\",\"F8:x3\",\"F9:cid\",\"F10:s\",\"F11:ocid\",\"F12:s1\",\"F13:s2\",\"F14:s3\"],\
\"CQUAD4\":[\"F1:card_name\",\"F2:id\",\"F3:pid\",\"F4:g1\",\"F5:g2\",\"F6:g3\",\"F7:g4\",\"F8:theta_or_mcid\",\"F9:zoffs\",\"F10:tflag\"],\
\"CTRIA3\":[\"F1:card_name\",\"F2:id\",\"F3:pid\",\"F4:g1\",\"F5:g2\",\"F6:g3\",\"F7:theta_or_mcid\",\"F8:zoffs\",\"F9:tflag\",\"F10:t1\"],\
\"ENDDATA\":[],\
\"FORCE\":[\"F1:card_name\",\"F2:sid\",\"F3:g\",\"F4:cid\",\"F5:f\",\"F6:n1\",\"F7:n2\",\"F8:n3\"],\
\"GRID\":[\"F1:card_name\",\"F2:id\",\"F3:cp\",\"F4:x1\",\"F5:x2\",\"F6:x3\",\"F7:cd\",\"F8:ps\",\"F9:seid\"],\
\"HMMOVE\":[\"F1:card_name\",\"F2:collector_id\",\"F3..F(n):IDs y rangos de elementos\"],\
\"INCLUDE\":[\"F1:card_name\",\"F2:target\"],\
\"MAT1\":[\"F1:card_name\",\"F2:mid\",\"F3:e\",\"F4:g\",\"F5:nu\",\"F6:rho\",\"F7:a\",\"F8:tref\",\"F9:ge\",\"F10:st\",\"F11:sc\",\"F12:ss\",\"F13:mcsid\"],\
\"MOMENT\":[\"F1:card_name\",\"F2:sid\",\"F3:g\",\"F4:cid\",\"F5:m\",\"F6:n1\",\"F7:n2\",\"F8:n3\"],\
\"PBUSH\":[\"F1:card_name\",\"F2:pid\",\"F3:k1\",\"F4:k2\",\"F5:k3\",\"F6:k4\",\"F7:k5\",\"F8:k6\",\"F9:b1\",\"F10:b2\",\"F11:b3\",\"F12:b4\",\"F13:b5\",\"F14:b6\",\"F15:ge1\",\"F16:ge2\",\"F17:ge3\",\"F18:ge4\",\"F19:ge5\",\"F20:ge6\",\"F21:sa\",\"F22:sb\"],\
\"PSHELL\":[\"F1:card_name\",\"F2:pid\",\"F3:mid1\",\"F4:t\",\"F5:mid2\",\"F6:twelve_i_over_t3\",\"F7:mid3\",\"F8:ts_over_t\",\"F9:nsm\",\"F10:z1\",\"F11:z2\",\"F12:mid4\"],\
\"RBE2\":[\"F1:card_name\",\"F2:eid\",\"F3:gn\",\"F4:cm\",\"F5..F(n-1):gm\",\"F(n):alpha (opcional)\"],\
\"RBE3\":[\"F1:card_name\",\"F2:eid\",\"F3:blank\",\"F4:refgrid\",\"F5:refc\",\"F6..F(n-2):remaining_fields (grupos de peso/componentes/nodos y UM)\",\"F(n-1):ALPHA (marcador opcional)\",\"F(n):alpha (valor opcional)\"]\
},\
\"notes\":[\
\"json_guide es una ayuda de lectura para ubicar secciones del JSON\",\
\"directories, files, dependencies, unresolved_references, optistruct_items, optistruct_collectors, optistruct_file_summaries, optistruct_model_summaries y models son objetos indexados por id\",\
\"optistruct_file_summaries y optistruct_model_summaries conservan el campo id; card_counts es un objeto indexado por card_name\",\
\"unresolved_references contiene objetos con id, file_id y reference\",\
\"los objetos indexados por internal ID conservan el orden de sus colecciones fuente; optistruct_items conserva el orden de lectura del archivo; grid_internal_ids conserva los internal IDs de GRID en orden de conectividad y quality aparece en CQUAD4/CTRIA3 cuando sus GRID se resuelven en coordenadas básicas\",\
\"optistruct_collectors agrupa collectors COMP por modelo; item_ids referencia sus tarjetas en optistruct_items, quality resume los peores checks de los elementos con quality y percentage_of_tria cuenta los CTRIA frente a CTRIA+CQUAD referenciados\",\
\"optistruct_file_summaries resume conteos por archivo\",\
\"optistruct_model_summaries resume conteos agregados por modelo\"\
]
}"
    .to_string()
}

fn serialize_grid_card(card: &GridCard) -> String {
    format!(
        "{{\"id\":{},\"cp\":{},\"x1\":{},\"x2\":{},\"x3\":{},\"cd\":{},\"ps\":{},\"seid\":{}}}",
        serialize_opt_i64(card.id),
        serialize_opt_i64(card.cp),
        serialize_opt_f64(card.x1),
        serialize_opt_f64(card.x2),
        serialize_opt_f64(card.x3),
        serialize_opt_i64(card.cd),
        serialize_opt_string(card.ps.as_deref()),
        serialize_opt_i64(card.seid)
    )
}

fn serialize_cquad4_card(card: &Cquad4Card) -> String {
    format!(
        "{{\"id\":{},\"pid\":{},\"g1\":{},\"g2\":{},\"g3\":{},\"g4\":{},\"theta_or_mcid\":{},\"zoffs\":{},\"tflag\":{},\"t1\":{},\"t2\":{},\"t3\":{},\"t4\":{}}}",
        serialize_opt_i64(card.id),
        serialize_opt_i64(card.pid),
        serialize_opt_i64(card.g1),
        serialize_opt_i64(card.g2),
        serialize_opt_i64(card.g3),
        serialize_opt_i64(card.g4),
        serialize_opt_string(card.theta_or_mcid.as_deref()),
        serialize_opt_f64(card.zoffs),
        serialize_opt_i64(card.tflag),
        serialize_opt_f64(card.t1),
        serialize_opt_f64(card.t2),
        serialize_opt_f64(card.t3),
        serialize_opt_f64(card.t4)
    )
}

fn serialize_ctria3_card(card: &Ctria3Card) -> String {
    format!(
        "{{\"id\":{},\"pid\":{},\"g1\":{},\"g2\":{},\"g3\":{},\"theta_or_mcid\":{},\"zoffs\":{},\"tflag\":{},\"t1\":{},\"t2\":{},\"t3\":{}}}",
        serialize_opt_i64(card.id),
        serialize_opt_i64(card.pid),
        serialize_opt_i64(card.g1),
        serialize_opt_i64(card.g2),
        serialize_opt_i64(card.g3),
        serialize_opt_string(card.theta_or_mcid.as_deref()),
        serialize_opt_f64(card.zoffs),
        serialize_opt_i64(card.tflag),
        serialize_opt_f64(card.t1),
        serialize_opt_f64(card.t2),
        serialize_opt_f64(card.t3)
    )
}

fn serialize_force_card(card: &ForceCard) -> String {
    format!(
        "{{\"sid\":{},\"g\":{},\"cid\":{},\"f\":{},\"n1\":{},\"n2\":{},\"n3\":{}}}",
        serialize_opt_i64(card.sid),
        serialize_opt_i64(card.g),
        serialize_opt_i64(card.cid),
        serialize_opt_f64(card.f),
        serialize_opt_f64(card.n1),
        serialize_opt_f64(card.n2),
        serialize_opt_f64(card.n3)
    )
}

fn serialize_moment_card(card: &MomentCard) -> String {
    format!(
        "{{\"sid\":{},\"g\":{},\"cid\":{},\"m\":{},\"n1\":{},\"n2\":{},\"n3\":{}}}",
        serialize_opt_i64(card.sid),
        serialize_opt_i64(card.g),
        serialize_opt_i64(card.cid),
        serialize_opt_f64(card.m),
        serialize_opt_f64(card.n1),
        serialize_opt_f64(card.n2),
        serialize_opt_f64(card.n3)
    )
}

fn serialize_cbush_card(card: &CbushCard) -> String {
    format!(
        "{{\"eid\":{},\"pid\":{},\"ga\":{},\"gb\":{},\"g0\":{},\"x1\":{},\"x2\":{},\"x3\":{},\"cid\":{},\"s\":{},\"ocid\":{},\"s1\":{},\"s2\":{},\"s3\":{}}}",
        serialize_opt_i64(card.eid),
        serialize_opt_i64(card.pid),
        serialize_opt_i64(card.ga),
        serialize_opt_i64(card.gb),
        serialize_opt_i64(card.g0),
        serialize_opt_f64(card.x1),
        serialize_opt_f64(card.x2),
        serialize_opt_f64(card.x3),
        serialize_opt_i64(card.cid),
        serialize_opt_f64(card.s),
        serialize_opt_i64(card.ocid),
        serialize_opt_f64(card.s1),
        serialize_opt_f64(card.s2),
        serialize_opt_f64(card.s3)
    )
}

fn serialize_pbush_card(card: &PbushCard) -> String {
    format!(
        "{{\"pid\":{},\"k1\":{},\"k2\":{},\"k3\":{},\"k4\":{},\"k5\":{},\"k6\":{},\"b1\":{},\"b2\":{},\"b3\":{},\"b4\":{},\"b5\":{},\"b6\":{},\"ge1\":{},\"ge2\":{},\"ge3\":{},\"ge4\":{},\"ge5\":{},\"ge6\":{},\"sa\":{},\"sb\":{}}}",
        serialize_opt_i64(card.pid),
        serialize_opt_f64(card.k1),
        serialize_opt_f64(card.k2),
        serialize_opt_f64(card.k3),
        serialize_opt_f64(card.k4),
        serialize_opt_f64(card.k5),
        serialize_opt_f64(card.k6),
        serialize_opt_f64(card.b1),
        serialize_opt_f64(card.b2),
        serialize_opt_f64(card.b3),
        serialize_opt_f64(card.b4),
        serialize_opt_f64(card.b5),
        serialize_opt_f64(card.b6),
        serialize_opt_f64(card.ge1),
        serialize_opt_f64(card.ge2),
        serialize_opt_f64(card.ge3),
        serialize_opt_f64(card.ge4),
        serialize_opt_f64(card.ge5),
        serialize_opt_f64(card.ge6),
        serialize_opt_f64(card.sa),
        serialize_opt_f64(card.sb)
    )
}

fn serialize_pshell_card(card: &PshellCard) -> String {
    format!(
        "{{\"pid\":{},\"mid1\":{},\"t\":{},\"mid2\":{},\"twelve_i_over_t3\":{},\"mid3\":{},\"ts_over_t\":{},\"nsm\":{},\"z1\":{},\"z2\":{},\"mid4\":{}}}",
        serialize_opt_i64(card.pid),
        serialize_opt_i64(card.mid1),
        serialize_opt_f64(card.t),
        serialize_opt_i64(card.mid2),
        serialize_opt_f64(card.twelve_i_over_t3),
        serialize_opt_i64(card.mid3),
        serialize_opt_f64(card.ts_over_t),
        serialize_opt_f64(card.nsm),
        serialize_opt_f64(card.z1),
        serialize_opt_f64(card.z2),
        serialize_opt_i64(card.mid4)
    )
}

fn serialize_mat1_card(card: &Mat1Card) -> String {
    format!(
        "{{\"mid\":{},\"e\":{},\"g\":{},\"nu\":{},\"rho\":{},\"a\":{},\"tref\":{},\"ge\":{},\"st\":{},\"sc\":{},\"ss\":{},\"mcsid\":{}}}",
        serialize_opt_i64(card.mid),
        serialize_opt_f64(card.e),
        serialize_opt_f64(card.g),
        serialize_opt_f64(card.nu),
        serialize_opt_f64(card.rho),
        serialize_opt_f64(card.a),
        serialize_opt_f64(card.tref),
        serialize_opt_f64(card.ge),
        serialize_opt_f64(card.st),
        serialize_opt_f64(card.sc),
        serialize_opt_f64(card.ss),
        serialize_opt_i64(card.mcsid)
    )
}

fn serialize_rbe2_card(card: &Rbe2Card) -> String {
    let gm = card
        .gm
        .iter()
        .map(|value| serialize_opt_i64(*value))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"eid\":{},\"gn\":{},\"cm\":{},\"gm\":[{}],\"alpha\":{}}}",
        serialize_opt_i64(card.eid),
        serialize_opt_i64(card.gn),
        serialize_opt_string(card.cm.as_deref()),
        gm,
        serialize_opt_f64(card.alpha)
    )
}

fn serialize_rbe3_card(card: &Rbe3Card) -> String {
    format!(
        "{{\"eid\":{},\"refgrid\":{},\"refc\":{},\"remaining_fields\":{},\"alpha\":{}}}",
        serialize_opt_i64(card.eid),
        serialize_opt_i64(card.refgrid),
        serialize_opt_string(card.refc.as_deref()),
        serialize_string_array(&card.remaining_fields),
        serialize_opt_f64(card.alpha)
    )
}

fn serialize_include_card(card: &IncludeCard) -> String {
    format!("{{\"target\":\"{}\"}}", escape(&card.target))
}

fn serialize_begin_bulk_card(_: &BeginBulkCard) -> String {
    "{}".to_string()
}

fn serialize_enddata_card(_: &EndDataCard) -> String {
    "{}".to_string()
}

fn serialize_unknown_card(card: &UnknownCard) -> String {
    format!("{{\"card_name\":\"{}\"}}", escape(&card.card_name))
}

fn serialize_opt_i64(value: Option<i64>) -> String {
    value
        .map(|v| v.to_string())
        .unwrap_or_else(|| "null".to_string())
}

fn serialize_opt_f64(value: Option<f64>) -> String {
    value
        .map(|v| v.to_string())
        .unwrap_or_else(|| "null".to_string())
}

fn serialize_opt_string(value: Option<&str>) -> String {
    value
        .map(serialize_json_string)
        .unwrap_or_else(|| "null".to_string())
}

fn serialize_opt_string_array(values: &[Option<String>]) -> String {
    let values = values
        .iter()
        .map(|value| {
            value
                .as_deref()
                .map(serialize_json_string)
                .unwrap_or_else(|| "null".to_string())
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("[{values}]")
}

fn serialize_string_array(values: &[String]) -> String {
    let mut out = String::from("[");
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(&escape(value));
        out.push('"');
    }
    out.push(']');
    out
}

fn serialize_usize_array(values: &[usize]) -> String {
    let values = values
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",");
    format!("[{values}]")
}

fn serialize_file_compact(file: &FileNode) -> String {
    serialize_json_object(vec![
        (
            "category".to_string(),
            serialize_json_string(file_category_label(&file.category)),
        ),
        (
            "changed_since_last_scan".to_string(),
            file.changed_since_last_scan.to_string(),
        ),
        (
            "extension".to_string(),
            file.extension
                .as_deref()
                .map(serialize_json_string)
                .unwrap_or_else(|| "null".to_string()),
        ),
        ("id".to_string(), serialize_json_string(&file.id)),
        (
            "modified_unix_secs".to_string(),
            file.modified_unix_secs.to_string(),
        ),
        ("name".to_string(), serialize_json_string(&file.name)),
        (
            "path".to_string(),
            serialize_json_string(&file.path.display().to_string()),
        ),
        ("size".to_string(), file.size.to_string()),
        (
            "solver_hint".to_string(),
            serialize_json_string(solver_label(&file.solver_hint)),
        ),
    ])
}

fn serialize_dep_compact(dep: &DependencyEdge) -> String {
    serialize_json_object(vec![
        (
            "from_file_id".to_string(),
            serialize_json_string(&dep.from_file_id),
        ),
        ("id".to_string(), serialize_json_string(&dep.id)),
        (
            "reference".to_string(),
            serialize_json_string(&dep.reference),
        ),
        (
            "to_file_id".to_string(),
            serialize_json_string(&dep.to_file_id),
        ),
    ])
}

fn serialize_unresolved_reference_compact(reference: &UnresolvedReference) -> String {
    serialize_json_object(vec![
        (
            "file_id".to_string(),
            serialize_json_string(&reference.file_id),
        ),
        ("id".to_string(), serialize_json_string(&reference.id)),
        (
            "reference".to_string(),
            serialize_json_string(&reference.reference),
        ),
    ])
}

fn serialize_model_compact(model: &Model) -> String {
    serialize_json_object(vec![
        (
            "file_ids".to_string(),
            serialize_string_array(&model.file_ids),
        ),
        ("id".to_string(), serialize_json_string(&model.id)),
        ("name".to_string(), serialize_json_string(&model.name)),
        (
            "root_file_id".to_string(),
            serialize_json_string(&model.root_file_id),
        ),
        (
            "solver".to_string(),
            serialize_json_string(solver_label(&model.solver)),
        ),
    ])
}

fn serialize_pretty(content: &ModelContent) -> String {
    let compact = serialize_compact(content);
    pretty_json_like(&compact)
}

fn pretty_json_like(input: &str) -> String {
    let mut out = String::new();
    let mut indent = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for ch in input.chars() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
            }
            '{' | '[' => {
                out.push(ch);
                out.push('\n');
                indent += 2;
                out.push_str(&" ".repeat(indent));
            }
            '}' | ']' => {
                out.push('\n');
                indent = indent.saturating_sub(2);
                out.push_str(&" ".repeat(indent));
                out.push(ch);
            }
            ',' => {
                out.push(ch);
                out.push('\n');
                out.push_str(&" ".repeat(indent));
            }
            ':' => {
                out.push(':');
                out.push(' ');
            }
            _ => out.push(ch),
        }
    }

    out
}

fn solver_label(kind: &SolverKind) -> &'static str {
    match kind {
        SolverKind::Unknown => "Unknown",
        SolverKind::Nastran => "NASTRAN",
        SolverKind::OptiStruct => "OptiStruct",
        SolverKind::Abaqus => "ABAQUS",
    }
}

fn file_category_label(category: &FileCategory) -> &'static str {
    match category {
        FileCategory::Model => "Model",
        FileCategory::NonModel => "NonModel",
    }
}

fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::{
        SCHEMA_CONTRACT_MARKER, schema_contract_marker, serialize_compact,
        serialize_optistruct_item_compact,
    };
    use crate::model::{
        BeginBulkCard, DependencyEdge, DirectoryNode, ElementQuality, FileCategory, FileNode,
        HMNameCommentFields, HyperMeshCommentFields, Model, ModelContent, OptiStructCardCount,
        OptiStructCardItem, OptiStructCardKind, OptiStructCollector, OptiStructCollectorQuality,
        OptiStructCommentKind, OptiStructFileSummary, OptiStructItem, OptiStructLocation,
        OptiStructModelSummary, SCHEMA_VERSION, SolverKind, UnresolvedReference,
    };
    use std::path::PathBuf;

    fn short_card(name: &str, values: &[&str]) -> String {
        let mut lines = Vec::new();
        for (line_index, chunk) in values.chunks(9).enumerate() {
            let mut line = if line_index == 0 {
                format!("{name:<8}")
            } else {
                "*       ".to_string()
            };
            for value in chunk {
                line.push_str(&format!("{value:<8}"));
            }
            lines.push(line.trim_end().to_string());
        }
        lines.join("\n")
    }

    fn object_keys(json: &str) -> Vec<String> {
        fn skip_whitespace(bytes: &[u8], mut index: usize) -> usize {
            while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
                index += 1;
            }
            index
        }

        fn skip_string(bytes: &[u8], mut index: usize) -> usize {
            assert_eq!(bytes[index], b'"');
            index += 1;
            while index < bytes.len() {
                match bytes[index] {
                    b'\\' => index += 2,
                    b'"' => return index + 1,
                    _ => index += 1,
                }
            }
            panic!("unterminated JSON string");
        }

        fn skip_value(bytes: &[u8], index: usize) -> usize {
            let index = skip_whitespace(bytes, index);
            match bytes[index] {
                b'"' => skip_string(bytes, index),
                b'{' | b'[' => {
                    let mut expected = vec![if bytes[index] == b'{' { b'}' } else { b']' }];
                    let mut cursor = index + 1;
                    while let Some(&byte) = bytes.get(cursor) {
                        match byte {
                            b'"' => cursor = skip_string(bytes, cursor),
                            b'{' => {
                                expected.push(b'}');
                                cursor += 1;
                            }
                            b'[' => {
                                expected.push(b']');
                                cursor += 1;
                            }
                            b'}' | b']' => {
                                assert_eq!(expected.pop(), Some(byte));
                                cursor += 1;
                                if expected.is_empty() {
                                    return cursor;
                                }
                            }
                            _ => cursor += 1,
                        }
                    }
                    panic!("unterminated JSON object or array");
                }
                _ => {
                    let mut cursor = index;
                    while bytes
                        .get(cursor)
                        .is_some_and(|byte| !matches!(byte, b',' | b'}'))
                    {
                        cursor += 1;
                    }
                    cursor
                }
            }
        }

        let bytes = json.as_bytes();
        let mut index = skip_whitespace(bytes, 0);
        assert_eq!(bytes[index], b'{');
        index += 1;
        let mut keys = Vec::new();
        loop {
            index = skip_whitespace(bytes, index);
            if bytes[index] == b'}' {
                return keys;
            }
            let key_start = index + 1;
            index = skip_string(bytes, index);
            keys.push(String::from_utf8_lossy(&bytes[key_start..index - 1]).into_owned());
            index = skip_whitespace(bytes, index);
            assert_eq!(bytes[index], b':');
            index = skip_value(bytes, index + 1);
            index = skip_whitespace(bytes, index);
            if bytes[index] == b',' {
                index += 1;
            } else {
                assert_eq!(bytes[index], b'}');
                return keys;
            }
        }
    }

    fn assert_alphabetical_fields(json: &str) {
        let keys = object_keys(json);
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(
            keys, sorted,
            "JSON object keys should be alphabetical: {json}"
        );
    }

    fn sample_content() -> ModelContent {
        let model_file_path = PathBuf::from("C:\\models\\main.fem");
        let location = OptiStructLocation {
            file_id: "file-1".to_string(),
            file_name: "main.fem".to_string(),
            file_path: model_file_path.clone(),
            start_line: 1,
            end_line: 1,
            ordinal: 1,
        };

        ModelContent {
            schema_version: SCHEMA_VERSION.to_string(),
            root_directory: PathBuf::from("C:\\models"),
            directories: vec![DirectoryNode {
                id: "dir-1".to_string(),
                name: "models".to_string(),
                path: PathBuf::from("C:\\models"),
            }],
            files: vec![FileNode {
                id: "file-1".to_string(),
                name: "main.fem".to_string(),
                path: model_file_path.clone(),
                extension: Some("fem".to_string()),
                size: 10,
                modified_unix_secs: 1,
                changed_since_last_scan: false,
                category: FileCategory::Model,
                solver_hint: SolverKind::OptiStruct,
            }],
            dependencies: vec![DependencyEdge {
                id: "dep-1".to_string(),
                from_file_id: "file-1".to_string(),
                to_file_id: "file-2".to_string(),
                reference: "submodel.fem".to_string(),
            }],
            unresolved_references: vec![UnresolvedReference {
                id: "unresolved-1".to_string(),
                file_id: "file-1".to_string(),
                reference: "missing.fem".to_string(),
            }],
            optistruct_items: vec![OptiStructItem::Card(OptiStructCardItem {
                id: "item-1".to_string(),
                location: location.clone(),
                text: "BEGIN BULK".to_string(),
                card_name: "BEGIN BULK".to_string(),
                grid_internal_ids: None,
                quality: None,
                long_format: false,
                fields: Vec::new(),
                kind: OptiStructCardKind::BeginBulk(BeginBulkCard),
            })],
            optistruct_collectors: vec![OptiStructCollector {
                id: "collector-1".to_string(),
                model_id: "model-1".to_string(),
                collector_type: "COMP".to_string(),
                collector_id: "1".to_string(),
                name: "panel".to_string(),
                file_id: "file-1".to_string(),
                file_name: "main.fem".to_string(),
                file_path: model_file_path.clone(),
                line_definition: 1,
                line_instance: vec![2, 3],
                line_population: vec![4],
                item_ids: vec!["item-1".to_string()],
                quality: None,
            }],
            optistruct_file_summaries: vec![OptiStructFileSummary {
                file_id: "file-1".to_string(),
                file_name: "main.fem".to_string(),
                file_path: model_file_path,
                total_non_empty_lines: 1,
                covered_non_empty_lines: 1,
                line_coverage_ok: true,
                total_items: 1,
                comment_items: 0,
                hypermesh_comment_items: 0,
                text_items: 0,
                card_items: 1,
                card_counts: vec![OptiStructCardCount {
                    card_name: "BEGIN BULK".to_string(),
                    count: 1,
                }],
            }],
            optistruct_model_summaries: vec![OptiStructModelSummary {
                model_id: "model-1".to_string(),
                model_name: "main.fem".to_string(),
                total_non_empty_lines: 1,
                covered_non_empty_lines: 1,
                line_coverage_ok: true,
                total_items: 1,
                comment_items: 0,
                hypermesh_comment_items: 0,
                text_items: 0,
                card_items: 1,
                card_counts: vec![OptiStructCardCount {
                    card_name: "BEGIN BULK".to_string(),
                    count: 1,
                }],
            }],
            models: vec![Model {
                id: "model-1".to_string(),
                name: "main.fem".to_string(),
                root_file_id: "file-1".to_string(),
                file_ids: vec!["file-1".to_string()],
                solver: SolverKind::OptiStruct,
            }],
        }
    }

    #[test]
    fn card_items_use_text_key_and_begin_bulk_has_no_fields() {
        let json = serialize_compact(&sample_content());
        assert!(json.contains("\"type\":\"Card\""));
        assert!(json.contains("\"text\":\"BEGIN BULK\""));
        assert!(json.contains("\"card_name\":\"BEGIN BULK\""));
        assert!(json.contains("\"fields\":[]"));
        assert!(!json.contains("\"raw_text\""));
        assert!(!json.contains("\"kind\":"));
    }

    #[test]
    fn collections_remain_id_keyed_with_card_counts_by_name() {
        let json = serialize_compact(&sample_content());

        assert!(json.contains("\"directories\":{\"dir-1\":{\"id\":\"dir-1\""));
        assert!(json.contains(
            "\"files\":{\"file-1\":{\"category\":\"Model\",\"changed_since_last_scan\":false,\"extension\":\"fem\",\"id\":\"file-1\""
        ));
        assert!(json.contains(
            "\"dependencies\":{\"dep-1\":{\"from_file_id\":\"file-1\",\"id\":\"dep-1\",\"reference\":\"submodel.fem\",\"to_file_id\":\"file-2\"}"
        ));
        assert!(json.contains(
            "\"unresolved_references\":{\"unresolved-1\":{\"file_id\":\"file-1\",\"id\":\"unresolved-1\",\"reference\":\"missing.fem\"}"
        ));
        assert!(json.contains(
            "\"optistruct_items\":{\"item-1\":{\"attributes\":{},\"card_name\":\"BEGIN BULK\",\"fields\":[],\"id\":\"item-1\""
        ));
        assert!(json.contains(
            "\"optistruct_collectors\":{\"collector-1\":{\"collector_id\":\"1\",\"collector_type\":\"COMP\",\"file_id\":\"file-1\",\"file_name\":\"main.fem\",\"file_path\":\"C:\\\\models\\\\main.fem\",\"id\":\"collector-1\""
        ));
        assert!(json.contains("\"item_ids\":[\"item-1\"]"));
        assert!(json.contains(
            "\"optistruct_file_summaries\":{\"file-1\":{\"card_counts\":{\"BEGIN BULK\":1},\"card_items\":1,\"comment_items\":0"
        ));
        assert!(json.contains(
            "\"optistruct_model_summaries\":{\"model-1\":{\"card_counts\":{\"BEGIN BULK\":1},\"card_items\":1,\"comment_items\":0"
        ));
        assert!(json.contains("\"card_counts\":{\"BEGIN BULK\":1}"));
        assert!(
            json.contains("\"models\":{\"model-1\":{\"file_ids\":[\"file-1\"],\"id\":\"model-1\"")
        );
        assert!(json.contains("\"schema_version\":\"2.0.12\""));
    }

    #[test]
    fn serializes_collector_quality_summary_when_available() {
        let mut content = sample_content();
        content.optistruct_collectors[0].quality = Some(OptiStructCollectorQuality {
            aspect_ratio: 3.0,
            chordal_deviation: 0.3,
            jacobian: 0.6,
            taper: 0.4,
            warpage: Some(15.0),
            skew: 20.0,
            min_angle: 30.0,
            max_angle: 110.0,
            percentage_of_tria: 50.0,
        });

        let serialized =
            super::serialize_optistruct_collector_compact(&content.optistruct_collectors[0]);
        assert_alphabetical_fields(&serialized);
        assert!(serialized.contains(
            "\"quality\":{\"aspect_ratio\":3,\"chordal_deviation\":0.3,\"jacobian\":0.6,\"max_angle\":110,\"min_angle\":30,\"percentage_of_tria\":50,\"skew\":20,\"taper\":0.4,\"warpage\":15}"
        ));
    }

    #[test]
    fn id_keyed_collection_keys_preserve_source_order() {
        let mut content = sample_content();

        let mut first_directory = content.directories[0].clone();
        first_directory.id = "id-z".to_string();
        let mut second_directory = first_directory.clone();
        second_directory.id = "id-a".to_string();
        content.directories = vec![first_directory, second_directory];

        let mut first_file = content.files[0].clone();
        first_file.id = "id-z".to_string();
        let mut second_file = first_file.clone();
        second_file.id = "id-a".to_string();
        content.files = vec![first_file, second_file];

        let mut first_dependency = content.dependencies[0].clone();
        first_dependency.id = "id-z".to_string();
        let mut second_dependency = first_dependency.clone();
        second_dependency.id = "id-a".to_string();
        content.dependencies = vec![first_dependency, second_dependency];

        let mut first_reference = content.unresolved_references[0].clone();
        first_reference.id = "id-z".to_string();
        let mut second_reference = first_reference.clone();
        second_reference.id = "id-a".to_string();
        content.unresolved_references = vec![first_reference, second_reference];

        let OptiStructItem::Card(original_item) = &content.optistruct_items[0] else {
            panic!("sample card should exist");
        };
        let mut first_item = original_item.clone();
        first_item.id = "id-z".to_string();
        let mut second_item = first_item.clone();
        second_item.id = "id-a".to_string();
        content.optistruct_items = vec![
            OptiStructItem::Card(first_item),
            OptiStructItem::Card(second_item),
        ];

        let mut first_collector = content.optistruct_collectors[0].clone();
        first_collector.id = "id-z".to_string();
        let mut second_collector = first_collector.clone();
        second_collector.id = "id-a".to_string();
        content.optistruct_collectors = vec![first_collector, second_collector];

        let mut first_file_summary = content.optistruct_file_summaries[0].clone();
        first_file_summary.file_id = "id-z".to_string();
        let mut second_file_summary = first_file_summary.clone();
        second_file_summary.file_id = "id-a".to_string();
        content.optistruct_file_summaries = vec![first_file_summary, second_file_summary];

        let mut first_model_summary = content.optistruct_model_summaries[0].clone();
        first_model_summary.model_id = "id-z".to_string();
        let mut second_model_summary = first_model_summary.clone();
        second_model_summary.model_id = "id-a".to_string();
        content.optistruct_model_summaries = vec![first_model_summary, second_model_summary];

        let mut first_model = content.models[0].clone();
        first_model.id = "id-z".to_string();
        let mut second_model = first_model.clone();
        second_model.id = "id-a".to_string();
        content.models = vec![first_model, second_model];

        for json in [
            serialize_compact(&content),
            super::serialize_pretty(&content),
        ] {
            for collection in [
                "directories",
                "files",
                "dependencies",
                "unresolved_references",
                "optistruct_items",
                "optistruct_collectors",
                "optistruct_file_summaries",
                "optistruct_model_summaries",
                "models",
            ] {
                let member = format!("\"{collection}\":");
                let collection_start = json
                    .find(&member)
                    .unwrap_or_else(|| panic!("{collection} should be serialized"));
                let collection_keys = object_keys(&json[collection_start + member.len()..]);

                assert_eq!(collection_keys, ["id-z", "id-a"], "{collection}");
            }
        }
    }

    #[test]
    fn entity_json_fields_are_alphabetical_except_card_attributes() {
        let content = sample_content();
        assert_alphabetical_fields(&serialize_compact(&content));
        assert_alphabetical_fields(&super::serialize_json_guide_compact());
        assert_alphabetical_fields(&super::serialize_file_compact(&content.files[0]));
        assert_alphabetical_fields(&super::serialize_model_compact(&content.models[0]));
        assert_alphabetical_fields(&super::serialize_dep_compact(&content.dependencies[0]));
        assert_alphabetical_fields(&super::serialize_unresolved_reference_compact(
            &content.unresolved_references[0],
        ));
        assert_alphabetical_fields(&super::serialize_optistruct_collector_compact(
            &content.optistruct_collectors[0],
        ));
        assert_alphabetical_fields(&super::serialize_optistruct_file_summary_compact(
            &content.optistruct_file_summaries[0],
        ));
        assert_alphabetical_fields(&super::serialize_optistruct_model_summary_compact(
            &content.optistruct_model_summaries[0],
        ));
        assert_alphabetical_fields(&super::serialize_optistruct_item_compact(
            &content.optistruct_items[0],
        ));
        let OptiStructItem::Card(card) = &content.optistruct_items[0] else {
            panic!("sample card should exist");
        };
        assert_alphabetical_fields(&super::serialize_optistruct_location_compact(
            &card.location,
        ));
        assert_alphabetical_fields(&super::serialize_hypermesh_comment_fields(
            &HyperMeshCommentFields::HMName(HMNameCommentFields {
                entity_type: Some("COMP".to_string()),
                id: Some("1".to_string()),
                name: Some("Panel".to_string()),
                id_pool: Some("2".to_string()),
                raw_fields: vec!["COMP".to_string(), "1".to_string()],
            }),
        ));
    }

    #[test]
    fn new_optistruct_cards_serialize_typed_attributes_inside_card_items() {
        let source = [
            short_card(
                "CBUSH",
                &["601", "3", "604", "263", ".5773503", ".5773503", ".5773503"],
            ),
            short_card(
                "PBUSH",
                &[
                    "30", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13",
                    "14", "15", "16", "17", "18", "19", "20",
                ],
            ),
            short_card(
                "PSHELL",
                &[
                    "40", "50", "0.25", "51", "0.083", "52", "0.1", "0.01", "-0.125", "0.125", "53",
                ],
            ),
            short_card(
                "MAT1",
                &[
                    "60", "210000", "80000", "0.3", "7.8e-9", "1.2e-5", "20", "0.02", "100", "200",
                    "300", "4",
                ],
            ),
            short_card("RBE2", &["70", "1", "123", "2", "3", "4", "5", "0.01"]),
            short_card(
                "RBE3",
                &[
                    "80", "", "1", "123", "1.0", "123", "2", "3", "2.0", "456", "4", "5", "UM",
                    "7", "123", "ALPHA", "1.45e-5",
                ],
            ),
        ]
        .join("\n");
        let items = crate::optistruct::parse_file_items(
            "file:serialized-cards",
            &PathBuf::from("cards.fem"),
            &source,
        );
        let serialized = items
            .iter()
            .map(serialize_optistruct_item_compact)
            .collect::<Vec<_>>();

        assert!(serialized[0].contains("\"type\":\"Card\""));
        assert!(serialized[0].contains("\"card_name\":\"CBUSH\""));
        assert!(serialized[0].contains("\"attributes\":{\"eid\":601,\"pid\":3"));
        assert!(serialized[0].contains("\"x1\":0.5773503"));
        assert!(serialized[0].contains("\"x2\":0.5773503"));
        assert!(serialized[0].contains("\"x3\":0.5773503"));
        assert!(serialized[1].contains("\"card_name\":\"PBUSH\""));
        assert!(serialized[1].contains("\"k1\":1,"));
        assert!(serialized[1].contains("\"sb\":20}"));
        assert!(serialized[2].contains("\"card_name\":\"PSHELL\""));
        assert!(serialized[2].contains("\"twelve_i_over_t3\":0.083"));
        assert!(serialized[3].contains("\"card_name\":\"MAT1\""));
        assert!(serialized[3].contains("\"mcsid\":4"));
        assert!(serialized[4].contains("\"card_name\":\"RBE2\""));
        assert!(serialized[4].contains("\"gm\":[2,3,4,5]"));
        assert!(serialized[4].contains("\"alpha\":0.01"));
        assert!(serialized[5].contains("\"card_name\":\"RBE3\""));
        assert!(serialized[5].contains("\"remaining_fields\":[\"1.0\",\"123\""));
        assert!(serialized[5].contains("\"UM\",\"7\",\"123\"]"));
        assert!(serialized[5].contains("\"alpha\":0.0000145"));
    }

    #[test]
    fn serializes_quality_next_to_card_name_only_when_available() {
        let mut items = crate::optistruct::parse_file_items(
            "quality",
            &PathBuf::from("quality.fem"),
            "CQUAD4  20      1       1       2       3       4\nBEGIN BULK",
        );
        let quad = items
            .iter_mut()
            .find_map(|item| match item {
                OptiStructItem::Card(card) if card.card_name == "CQUAD4" => Some(card),
                _ => None,
            })
            .expect("quad card should be parsed");
        quad.grid_internal_ids = Some(vec![
            Some("grid-1".to_string()),
            Some("grid-2".to_string()),
            Some("grid-3".to_string()),
            Some("grid-4".to_string()),
        ]);
        quad.quality = Some(ElementQuality {
            aspect_ratio: 1.5,
            chordal_deviation: 0.0,
            jacobian: 1.0,
            taper: 0.0,
            warpage: Some(0.0),
            skew: 0.0,
            min_angle: 90.0,
            max_angle: 90.0,
        });
        let quality_json =
            super::serialize_element_quality(quad.quality.as_ref().expect("quality should be set"));

        let quad_json = items
            .iter()
            .find_map(|item| match item {
                OptiStructItem::Card(card) if card.card_name == "CQUAD4" => {
                    Some(serialize_optistruct_item_compact(item))
                }
                _ => None,
            })
            .expect("quad card should serialize");
        assert_alphabetical_fields(&quad_json);
        assert_alphabetical_fields(&quality_json);
        let begin_bulk_json = items
            .iter()
            .find_map(|item| match item {
                OptiStructItem::Card(card) if card.card_name == "BEGIN BULK" => {
                    Some(serialize_optistruct_item_compact(item))
                }
                _ => None,
            })
            .expect("BEGIN BULK card should serialize");

        assert!(
            quad_json
                .contains("\"grid_internal_ids\":[\"grid-1\",\"grid-2\",\"grid-3\",\"grid-4\"]")
        );
        assert!(quad_json.contains(
            "\"quality\":{\"aspect_ratio\":1.5,\"chordal_deviation\":0,\"jacobian\":1,\"max_angle\":90,\"min_angle\":90,\"skew\":0,\"taper\":0,\"warpage\":0}"
        ));
        assert!(!begin_bulk_json.contains("\"quality\":"));
    }

    #[test]
    fn hmmove_is_serialized_as_a_comment_only() {
        let items = crate::optistruct::parse_file_items(
            "file:hmmove",
            &PathBuf::from("model.fem"),
            "$HMMOVE        1\n$            153THRU         156",
        );
        let hmmove_comments = items
            .iter()
            .filter_map(|item| match item {
                OptiStructItem::Comment(comment)
                    if matches!(
                        comment.kind,
                        OptiStructCommentKind::HyperMeshComment {
                            ref tag,
                            fields: HyperMeshCommentFields::HMMove(_)
                        } if tag == "HMMOVE"
                    ) =>
                {
                    Some(serialize_optistruct_item_compact(item))
                }
                _ => None,
            })
            .collect::<Vec<_>>();

        assert_eq!(hmmove_comments.len(), 1);
        assert!(hmmove_comments[0].contains("\"type\":\"HyperMesh Comment\""));
        assert!(hmmove_comments[0].contains("\"hypermesh_tag\":\"HMMOVE\""));
        assert!(
            !items.iter().any(
                |item| matches!(item, OptiStructItem::Card(card) if card.card_name == "HMMOVE")
            )
        );
    }

    #[test]
    fn schema_version_is_reviewed_with_contract_marker() {
        let approved_versions = [("2.0.12", SCHEMA_CONTRACT_MARKER)];
        assert!(
            approved_versions
                .iter()
                .any(|(version, marker)| *version == SCHEMA_VERSION
                    && *marker == schema_contract_marker()),
            "Cambió el contrato JSON. Actualiza SCHEMA_VERSION y el marcador de contrato aprobado."
        );
    }
}
