use std::path::Path;

use crate::types::{ArchLayer, NodeKind};

/// Detect the architectural layer of a code element based on file path and naming patterns.
pub fn detect_layer(
    file_path: &Path,
    root_path: &Path,
    name: &str,
    kind: NodeKind,
) -> ArchLayer {
    let relative = file_path
        .strip_prefix(root_path)
        .unwrap_or(file_path);
    let path_str = relative.to_string_lossy().to_lowercase().replace('\\', "/");
    let name_lower = name.to_lowercase();

    // Test files
    if is_test_path(&path_str, &name_lower) {
        return ArchLayer::Test;
    }

    // Config files
    if is_config_path(&path_str, &name_lower) {
        return ArchLayer::Config;
    }

    // API layer
    if is_api_path(&path_str, &name_lower) {
        return ArchLayer::Api;
    }

    // UI layer
    if is_ui_path(&path_str, &name_lower) {
        return ArchLayer::Ui;
    }

    // Data layer
    if is_data_path(&path_str, &name_lower) {
        return ArchLayer::Data;
    }

    // Service layer
    if is_service_path(&path_str, &name_lower) {
        return ArchLayer::Service;
    }

    // Utility layer
    if is_utility_path(&path_str, &name_lower, kind) {
        return ArchLayer::Utility;
    }

    ArchLayer::Unknown
}

fn is_test_path(path: &str, name: &str) -> bool {
    let test_patterns = [
        "test/", "tests/", "_test.", "_test/", "test_", "spec/", "specs/",
        "__tests__/", ".test.", ".spec.", "_test.go", "_test.rs",
    ];
    for pattern in &test_patterns {
        if path.contains(pattern) {
            return true;
        }
    }
    if name.starts_with("test_") || name.starts_with("Test") || name.ends_with("Test") {
        return true;
    }
    false
}

fn is_config_path(path: &str, name: &str) -> bool {
    let config_patterns = [
        "config/", "configs/", "settings/", "env/",
        "config.", ".config.", "settings.",
    ];
    for pattern in &config_patterns {
        if path.contains(pattern) {
            return true;
        }
    }
    let config_names = ["config", "settings", "options", "env", "constants"];
    for cn in &config_names {
        if name == *cn {
            return true;
        }
    }
    false
}

fn is_api_path(path: &str, name: &str) -> bool {
    let api_patterns = [
        "api/", "routes/", "handlers/", "controllers/", "endpoints/",
        "router/", "middleware/", "handler.", "route.", "controller.",
        "grpc/", "graphql/", "rest/",
    ];
    for pattern in &api_patterns {
        if path.contains(pattern) {
            return true;
        }
    }
    let api_names = ["handler", "controller", "router", "route", "middleware", "endpoint"];
    for an in &api_names {
        if name.to_lowercase().contains(an) {
            return true;
        }
    }
    false
}

fn is_ui_path(path: &str, _name: &str) -> bool {
    let ui_patterns = [
        "ui/", "views/", "components/", "templates/", "pages/",
        "frontend/", "client/", "web/", "public/", "static/",
        ".tsx", ".jsx", "component.", "view.",
    ];
    for pattern in &ui_patterns {
        if path.contains(pattern) {
            return true;
        }
    }
    false
}

fn is_data_path(path: &str, name: &str) -> bool {
    let data_patterns = [
        "models/", "model/", "entities/", "entity/", "schemas/", "schema/",
        "db/", "database/", "repository/", "repositories/", "store/",
        "migration/", "migrations/", "orm/", "dao/",
    ];
    for pattern in &data_patterns {
        if path.contains(pattern) {
            return true;
        }
    }
    let data_names = ["model", "entity", "schema", "repository", "store", "dao"];
    for dn in &data_names {
        if name.to_lowercase().contains(dn) {
            return true;
        }
    }
    false
}

fn is_service_path(path: &str, name: &str) -> bool {
    let service_patterns = [
        "services/", "service/", "usecases/", "usecase/",
        "domain/", "core/", "business/", "logic/",
    ];
    for pattern in &service_patterns {
        if path.contains(pattern) {
            return true;
        }
    }
    let service_names = ["service", "manager", "processor", "engine", "worker"];
    for sn in &service_names {
        if name.to_lowercase().contains(sn) {
            return true;
        }
    }
    false
}

fn is_utility_path(path: &str, name: &str, kind: NodeKind) -> bool {
    let util_patterns = [
        "utils/", "util/", "helpers/", "helper/", "lib/", "common/",
        "shared/", "pkg/", "internal/", "tools/",
    ];
    for pattern in &util_patterns {
        if path.contains(pattern) {
            return true;
        }
    }
    let util_names = ["util", "helper", "utils", "helpers", "common", "shared"];
    for un in &util_names {
        if name.to_lowercase().contains(un) {
            return true;
        }
    }
    // Constants and type aliases are usually utility
    matches!(kind, NodeKind::Constant | NodeKind::TypeAlias)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn detect(path: &str, name: &str, kind: NodeKind) -> ArchLayer {
        detect_layer(
            &PathBuf::from(path),
            &PathBuf::from("."),
            name,
            kind,
        )
    }

    #[test]
    fn test_detect_test_layer() {
        assert_eq!(detect("tests/unit_test.rs", "test_foo", NodeKind::Function), ArchLayer::Test);
        assert_eq!(detect("src/foo_test.go", "TestFoo", NodeKind::Function), ArchLayer::Test);
        assert_eq!(detect("__tests__/app.test.ts", "App", NodeKind::Class), ArchLayer::Test);
    }

    #[test]
    fn test_detect_api_layer() {
        assert_eq!(detect("src/api/users.rs", "get_user", NodeKind::Function), ArchLayer::Api);
        assert_eq!(detect("handlers/auth.go", "LoginHandler", NodeKind::Function), ArchLayer::Api);
        assert_eq!(detect("routes/index.ts", "router", NodeKind::Variable), ArchLayer::Api);
        assert_eq!(detect("controllers/user_controller.py", "UserController", NodeKind::Class), ArchLayer::Api);
    }

    #[test]
    fn test_detect_service_layer() {
        assert_eq!(detect("services/auth.rs", "AuthService", NodeKind::Struct), ArchLayer::Service);
        assert_eq!(detect("domain/user.go", "UserManager", NodeKind::Struct), ArchLayer::Service);
    }

    #[test]
    fn test_detect_data_layer() {
        assert_eq!(detect("models/user.rs", "User", NodeKind::Struct), ArchLayer::Data);
        assert_eq!(detect("repository/user_repo.go", "UserRepository", NodeKind::Struct), ArchLayer::Data);
        assert_eq!(detect("db/schema.py", "Schema", NodeKind::Class), ArchLayer::Data);
    }

    #[test]
    fn test_detect_ui_layer() {
        assert_eq!(detect("components/Button.tsx", "Button", NodeKind::Function), ArchLayer::Ui);
        assert_eq!(detect("views/home.ts", "HomeView", NodeKind::Class), ArchLayer::Ui);
        assert_eq!(detect("pages/index.tsx", "Index", NodeKind::Function), ArchLayer::Ui);
    }

    #[test]
    fn test_detect_config_layer() {
        assert_eq!(detect("config/database.rs", "config", NodeKind::Struct), ArchLayer::Config);
        assert_eq!(detect("settings/app.py", "settings", NodeKind::Variable), ArchLayer::Config);
    }

    #[test]
    fn test_detect_utility_layer() {
        assert_eq!(detect("utils/helpers.rs", "format_date", NodeKind::Function), ArchLayer::Utility);
        assert_eq!(detect("lib/common.go", "helper", NodeKind::Function), ArchLayer::Utility);
        assert_eq!(detect("src/main.rs", "MAX_SIZE", NodeKind::Constant), ArchLayer::Utility);
    }

    #[test]
    fn test_detect_unknown_layer() {
        assert_eq!(detect("src/main.rs", "main", NodeKind::Function), ArchLayer::Unknown);
    }

    #[test]
    fn test_priority_test_over_other() {
        // Test layer should take priority
        assert_eq!(detect("tests/api/test_handler.rs", "test_get", NodeKind::Function), ArchLayer::Test);
    }
}
