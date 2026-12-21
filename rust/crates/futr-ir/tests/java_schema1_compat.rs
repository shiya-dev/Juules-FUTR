use futr_ir::Scene;
use serde_json::Value;

const JAVA_FIXTURE: &str = include_str!("fixtures/java-schema1-all-ops.json");

#[test]
fn reads_and_round_trips_every_java_schema_one_operation() {
    let scene = Scene::from_json(JAVA_FIXTURE).expect("Java schema-1 fixture must decode");
    assert_eq!(scene.schema, 1);
    assert_eq!(scene.width, 64);
    assert_eq!(scene.height, 64);
    assert_eq!(scene.commands.len(), 11);

    let encoded = scene.to_json().expect("scene must encode");
    let value: Value = serde_json::from_str(&encoded).expect("encoded JSON must be valid");
    let commands = value["commands"].as_array().expect("commands array");
    assert_eq!(commands[7]["lineWidth"].as_f64(), Some(2.0));
    assert_eq!(commands[9]["baselineY"].as_f64(), Some(20.0));
    assert_eq!(commands[10]["asset"], "icon");
    assert!(commands[10].get("assetId").is_none());

    let decoded = Scene::from_json(&encoded).expect("encoded scene must decode");
    assert_eq!(decoded, scene);
}
