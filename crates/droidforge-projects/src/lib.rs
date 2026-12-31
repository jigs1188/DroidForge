//! Android project detection, Gradle configuration parsing, project scaffolding,
//! and recent project management.

use std::path::{Path, PathBuf};

use chrono::Utc;
use droidforge_domain::{GradleProjectInspection, NewProjectRequest, Project, ProjectLanguage};
use droidforge_persistence::{Database, PersistenceError};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ProjectError {
    #[error("project directory does not exist: '{0}'")]
    NotFound(PathBuf),
    #[error("path is not a directory: '{0}'")]
    NotDirectory(PathBuf),
    #[error("project directory already exists and is not empty: '{0}'")]
    AlreadyExists(PathBuf),
    #[error("invalid project parameter: {0}")]
    InvalidInput(String),
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
    #[error("persistence error: {0}")]
    Persistence(#[from] PersistenceError),
}

/// Locate the project's Gradle Wrapper executable for the current OS.
pub fn find_gradle_wrapper(root: &Path) -> Option<PathBuf> {
    let candidates: &[&str] = if cfg!(windows) {
        &["gradlew.bat", "gradlew"]
    } else {
        &["gradlew", "gradlew.bat"]
    };
    candidates
        .iter()
        .map(|name| root.join(name))
        .find(|path| path.is_file())
}

/// Resolve the effective Gradle root directory for a project.
///
/// If `root` itself is not a Gradle root, checks standard monorepo Android subdirs
/// (such as `android/`, `client/android/`, `mobile/android/`) for Capacitor, React Native,
/// or multi-platform workspaces.
pub fn resolve_gradle_root(root: &Path) -> PathBuf {
    let is_gradle_dir = |dir: &Path| {
        dir.join("settings.gradle").is_file()
            || dir.join("settings.gradle.kts").is_file()
            || find_gradle_wrapper(dir).is_some()
            || dir.join("app/src/main/AndroidManifest.xml").is_file()
    };
    if is_gradle_dir(root) {
        return root.to_path_buf();
    }
    for sub in [
        "android",
        "client/android",
        "mobile/android",
        "app/android",
        "apps/mobile/android",
        "packages/mobile/android",
    ] {
        let cand = root.join(sub);
        if cand.is_dir() && is_gradle_dir(&cand) {
            return cand;
        }
    }
    root.to_path_buf()
}

/// Inspect a directory and parse its Android Gradle configuration.
pub fn inspect_project(root: &Path) -> Result<Project, ProjectError> {
    if !root.exists() {
        return Err(ProjectError::NotFound(root.to_path_buf()));
    }
    if !root.is_dir() {
        return Err(ProjectError::NotDirectory(root.to_path_buf()));
    }

    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "AndroidProject".to_string());

    let gradle_root = resolve_gradle_root(root);
    let gradle_wrapper_path = find_gradle_wrapper(&gradle_root);
    let has_settings = gradle_root.join("settings.gradle").is_file()
        || gradle_root.join("settings.gradle.kts").is_file();
    let has_build_file = gradle_root.join("build.gradle").is_file()
        || gradle_root.join("build.gradle.kts").is_file();
    let has_manifest = gradle_root
        .join("app/src/main/AndroidManifest.xml")
        .is_file()
        || gradle_root.join("src/main/AndroidManifest.xml").is_file();

    let modules = parse_settings_modules(&gradle_root);
    let android_app_modules = find_android_app_modules(&gradle_root, &modules);
    let is_android_project =
        has_manifest || (has_settings && (has_build_file || !android_app_modules.is_empty()));
    let language = detect_language(&gradle_root);
    let gradle_meta = parse_app_build_config_for_modules(&gradle_root, &android_app_modules);

    Ok(Project {
        id: Uuid::new_v4(),
        name,
        root_path: root.to_path_buf(),
        gradle_wrapper_path,
        language,
        application_id: gradle_meta.application_id,
        compile_sdk: gradle_meta.compile_sdk,
        min_sdk: gradle_meta.min_sdk,
        target_sdk: gradle_meta.target_sdk,
        modules,
        last_opened_at: Utc::now(),
        is_android_project,
    })
}

/// Create a new valid Android Gradle project scaffold (Kotlin or Java).
///
/// Note: Does not fabricate a binary `gradle-wrapper.jar`; run `gradle wrapper`
/// inside the created directory when a local Gradle distribution is available.
pub fn create_android_project(req: &NewProjectRequest) -> Result<Project, ProjectError> {
    let name = req.name.trim();
    let pkg = req.package_name.trim();
    validate_project_name(name)?;
    validate_package_name(pkg)?;

    let root = req.parent_dir.join(name);
    if root.exists() && std::fs::read_dir(&root)?.next().is_some() {
        return Err(ProjectError::AlreadyExists(root));
    }

    let pkg_path = pkg.replace('.', "/");
    let src_lang_dir = if req.use_kotlin { "kotlin" } else { "java" };
    let src_dir = root.join("app/src/main").join(src_lang_dir).join(&pkg_path);
    let res_layout_dir = root.join("app/src/main/res/layout");
    let res_values_dir = root.join("app/src/main/res/values");

    std::fs::create_dir_all(&src_dir)?;
    std::fs::create_dir_all(&res_layout_dir)?;
    std::fs::create_dir_all(&res_values_dir)?;

    std::fs::write(
        root.join("settings.gradle.kts"),
        format!(
            "pluginManagement {{\n    repositories {{\n        google()\n        mavenCentral()\n        gradlePluginPortal()\n    }}\n}}\ndependencyResolutionManagement {{\n    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)\n    repositories {{\n        google()\n        mavenCentral()\n    }}\n}}\n\nrootProject.name = \"{name}\"\ninclude(\":app\")\n"
        ),
    )?;

    let kotlin_plugin = if req.use_kotlin {
        "    id(\"org.jetbrains.kotlin.android\") version \"2.0.21\" apply false\n"
    } else {
        ""
    };
    std::fs::write(
        root.join("build.gradle.kts"),
        format!(
            "plugins {{\n    id(\"com.android.application\") version \"8.7.3\" apply false\n{kotlin_plugin}}}\n"
        ),
    )?;

    std::fs::write(
        root.join("gradle.properties"),
        "org.gradle.jvmargs=-Xmx2048m -Dfile.encoding=UTF-8\nandroid.useAndroidX=true\nkotlin.code.style=official\n",
    )?;

    let app_kotlin_plugin = if req.use_kotlin {
        "    id(\"org.jetbrains.kotlin.android\")\n"
    } else {
        ""
    };
    let app_kotlin_opts = if req.use_kotlin {
        "    kotlinOptions {\n        jvmTarget = \"17\"\n    }\n"
    } else {
        ""
    };
    std::fs::write(
        root.join("app/build.gradle.kts"),
        format!(
            "plugins {{\n    id(\"com.android.application\")\n{app_kotlin_plugin}}}\n\nandroid {{\n    namespace = \"{pkg}\"\n    compileSdk = {}\n\n    defaultConfig {{\n        applicationId = \"{pkg}\"\n        minSdk = {}\n        targetSdk = {}\n        versionCode = 1\n        versionName = \"1.0\"\n    }}\n\n    compileOptions {{\n        sourceCompatibility = JavaVersion.VERSION_17\n        targetCompatibility = JavaVersion.VERSION_17\n    }}\n{app_kotlin_opts}}}\n\ndependencies {{\n    implementation(\"androidx.core:core-ktx:1.15.0\")\n    implementation(\"androidx.appcompat:appcompat:1.7.0\")\n}}\n",
            req.target_sdk, req.min_sdk, req.target_sdk
        ),
    )?;

    std::fs::write(
        root.join("app/src/main/AndroidManifest.xml"),
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <application\n        android:allowBackup=\"true\"\n        android:label=\"@string/app_name\"\n        android:theme=\"@style/Theme.AppCompat.Light.NoActionBar\">\n        <activity\n            android:name=\".MainActivity\"\n            android:exported=\"true\">\n            <intent-filter>\n                <action android:name=\"android.intent.action.MAIN\" />\n                <category android:name=\"android.intent.category.LAUNCHER\" />\n            </intent-filter>\n        </activity>\n    </application>\n</manifest>\n",
    )?;

    std::fs::write(
        res_values_dir.join("strings.xml"),
        format!("<resources>\n    <string name=\"app_name\">{name}</string>\n</resources>\n"),
    )?;

    std::fs::write(
        res_layout_dir.join("activity_main.xml"),
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:layout_width=\"match_parent\"\n    android:layout_height=\"match_parent\"\n    android:gravity=\"center\"\n    android:orientation=\"vertical\">\n    <TextView\n        android:layout_width=\"wrap_content\"\n        android:layout_height=\"wrap_content\"\n        android:text=\"@string/app_name\" />\n</LinearLayout>\n",
    )?;

    if req.use_kotlin {
        std::fs::write(
            src_dir.join("MainActivity.kt"),
            format!(
                "package {pkg}\n\nimport android.os.Bundle\nimport androidx.appcompat.app.AppCompatActivity\n\nclass MainActivity : AppCompatActivity() {{\n    override fun onCreate(savedInstanceState: Bundle?) {{\n        super.onCreate(savedInstanceState)\n        setContentView(R.layout.activity_main)\n    }}\n}}\n"
            ),
        )?;
    } else {
        std::fs::write(
            src_dir.join("MainActivity.java"),
            format!(
                "package {pkg};\n\nimport android.os.Bundle;\nimport androidx.appcompat.app.AppCompatActivity;\n\npublic class MainActivity extends AppCompatActivity {{\n    @Override\n    protected void onCreate(Bundle savedInstanceState) {{\n        super.onCreate(savedInstanceState);\n        setContentView(R.layout.activity_main);\n    }}\n}}\n"
            ),
        )?;
    }

    inspect_project(&root)
}

#[derive(Default)]
struct AppBuildConfig {
    application_id: Option<String>,
    compile_sdk: Option<u32>,
    min_sdk: Option<u32>,
    target_sdk: Option<u32>,
}

fn module_dir(root: &Path, module: &str) -> PathBuf {
    let rel = module.trim_start_matches(':').replace(':', "/");
    if rel.is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel)
    }
}

pub fn find_module_build_file(root: &Path, module: &str) -> Option<PathBuf> {
    let dir = module_dir(root, module);
    ["build.gradle.kts", "build.gradle"]
        .into_iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
}

fn has_android_app_plugin(content: &str) -> bool {
    content.lines().any(|raw| {
        let line = raw.trim();
        !line.starts_with("//")
            && (line.contains("com.android.application")
                || line.contains("androidApplication")
                || line.contains("libs.plugins.android.application"))
    })
}

fn find_android_app_modules(root: &Path, modules: &[String]) -> Vec<String> {
    let mut app_modules = Vec::new();
    for module in modules {
        if let Some(build_file) = find_module_build_file(root, module)
            && let Ok(content) = std::fs::read_to_string(build_file)
            && has_android_app_plugin(&content)
        {
            app_modules.push(module.clone());
        }
    }
    app_modules
}

fn parse_app_build_config_for_modules(
    root: &Path,
    android_app_modules: &[String],
) -> AppBuildConfig {
    let mut cfg = AppBuildConfig::default();
    let mut candidates: Vec<PathBuf> = android_app_modules
        .iter()
        .filter_map(|m| find_module_build_file(root, m))
        .collect();
    for fallback in [
        "app/build.gradle.kts",
        "app/build.gradle",
        "build.gradle.kts",
        "build.gradle",
    ] {
        let path = root.join(fallback);
        if !candidates.contains(&path) {
            candidates.push(path);
        }
    }

    for build_path in candidates {
        let Ok(content) = std::fs::read_to_string(build_path) else {
            continue;
        };
        for line in content.lines() {
            let trimmed = line.trim();
            if cfg.application_id.is_none()
                && (trimmed.starts_with("applicationId") || trimmed.starts_with("namespace"))
            {
                cfg.application_id = extract_quoted_value(trimmed);
            }
            if cfg.compile_sdk.is_none()
                && (trimmed.starts_with("compileSdk") || trimmed.starts_with("compileSdkVersion"))
            {
                cfg.compile_sdk = extract_u32(trimmed);
            }
            if cfg.min_sdk.is_none()
                && (trimmed.starts_with("minSdk") || trimmed.starts_with("minSdkVersion"))
            {
                cfg.min_sdk = extract_u32(trimmed);
            }
            if cfg.target_sdk.is_none()
                && (trimmed.starts_with("targetSdk") || trimmed.starts_with("targetSdkVersion"))
            {
                cfg.target_sdk = extract_u32(trimmed);
            }
        }
        if cfg.application_id.is_some() && cfg.compile_sdk.is_some() {
            break;
        }
    }
    cfg
}

pub fn parse_settings_modules(root: &Path) -> Vec<String> {
    let mut modules = Vec::new();
    for candidate in ["settings.gradle.kts", "settings.gradle"] {
        let Ok(content) = std::fs::read_to_string(root.join(candidate)) else {
            continue;
        };
        modules.extend(parse_modules_from_text(&content));
        if !modules.is_empty() {
            break;
        }
    }
    modules
}

pub fn parse_modules_from_text(content: &str) -> Vec<String> {
    let mut modules = Vec::new();
    let mut in_block_comment = false;
    let mut in_multiline_include = false;

    for raw_line in content.lines() {
        let mut line = raw_line.trim().to_string();
        if in_block_comment {
            if let Some((_, after)) = line.split_once("*/") {
                line = after.trim().to_string();
                in_block_comment = false;
            } else {
                continue;
            }
        }
        while let Some((before, rest)) = line.split_once("/*") {
            if let Some((_, after)) = rest.split_once("*/") {
                line = format!("{} {}", before.trim(), after.trim());
            } else {
                line = before.trim().to_string();
                in_block_comment = true;
                break;
            }
        }
        if let Some((code, _)) = line.split_once("//") {
            line = code.trim().to_string();
        }
        if line.is_empty() {
            continue;
        }

        let is_include_stmt = line.starts_with("include")
            && line
                .get("include".len()..)
                .is_none_or(|rest| rest.starts_with([' ', '\t', '(']));
        if !is_include_stmt && !in_multiline_include {
            continue;
        }

        if is_include_stmt && line.contains('(') && !line.contains(')') {
            in_multiline_include = true;
        } else if in_multiline_include && line.contains(')') {
            in_multiline_include = false;
        }

        let mut active_quote: Option<char> = None;
        let mut current = String::new();
        for ch in line.chars() {
            match active_quote {
                Some(q) if ch == q => {
                    let trimmed_mod = current.trim();
                    if !trimmed_mod.is_empty()
                        && !trimmed_mod.starts_with("include")
                        && trimmed_mod.chars().all(|c| {
                            c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_' | '.')
                        })
                    {
                        let normalized = if trimmed_mod.starts_with(':') {
                            trimmed_mod.to_string()
                        } else {
                            format!(":{trimmed_mod}")
                        };
                        if !modules.contains(&normalized) {
                            modules.push(normalized);
                        }
                    }
                    current.clear();
                    active_quote = None;
                }
                Some(_) => current.push(ch),
                None if ch == '"' || ch == '\'' => {
                    active_quote = Some(ch);
                    current.clear();
                }
                None => {}
            }
        }
    }
    modules
}

fn detect_language(root: &Path) -> ProjectLanguage {
    let mut has_kt =
        root.join("build.gradle.kts").is_file() || root.join("settings.gradle.kts").is_file();
    let mut has_java = false;

    for dir in [
        root.join("app/src/main/java"),
        root.join("app/src/main/kotlin"),
        root.join("src/main/java"),
        root.join("src/main/kotlin"),
    ] {
        if dir.is_dir() {
            scan_extensions(&dir, 0, &mut has_kt, &mut has_java);
        }
    }

    match (has_kt, has_java) {
        (true, true) => ProjectLanguage::Mixed,
        (true, false) => ProjectLanguage::Kotlin,
        (false, true) => ProjectLanguage::Java,
        (false, false) => ProjectLanguage::Unknown,
    }
}

fn scan_extensions(dir: &Path, depth: usize, has_kt: &mut bool, has_java: &mut bool) {
    if depth > 6 || (*has_kt && *has_java) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_extensions(&path, depth + 1, has_kt, has_java);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            match ext {
                "kt" => *has_kt = true,
                "java" => *has_java = true,
                _ => {}
            }
        }
        if *has_kt && *has_java {
            return;
        }
    }
}

fn extract_quoted_value(line: &str) -> Option<String> {
    let quote = if line.contains('"') { '"' } else { '\'' };
    let mut parts = line.split(quote);
    let _prefix = parts.next()?;
    let value = parts.next()?.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn extract_u32(line: &str) -> Option<u32> {
    line.split(|c: char| !c.is_ascii_digit())
        .find(|tok| !tok.is_empty())
        .and_then(|tok| tok.parse::<u32>().ok())
}

/// Inspect Gradle root files, wrapper, version catalog, and Android application modules
/// ahead of a Gradle project sync or Kotlin LSP import.
pub fn inspect_gradle_project(root: &Path) -> Result<GradleProjectInspection, ProjectError> {
    if !root.exists() {
        return Err(ProjectError::NotFound(root.to_path_buf()));
    }
    if !root.is_dir() {
        return Err(ProjectError::NotDirectory(root.to_path_buf()));
    }

    let gradle_root = resolve_gradle_root(root);
    let root = gradle_root.as_path();

    let settings_file = ["settings.gradle.kts", "settings.gradle"]
        .into_iter()
        .map(|name| root.join(name))
        .find(|path| path.is_file());
    let root_build_file = ["build.gradle.kts", "build.gradle"]
        .into_iter()
        .map(|name| root.join(name))
        .find(|path| path.is_file());
    let wrapper_properties =
        Some(root.join("gradle/wrapper/gradle-wrapper.properties")).filter(|path| path.is_file());
    let gradle_version = wrapper_properties
        .as_deref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|content| parse_gradle_wrapper_version(&content));

    let version_catalog_path =
        Some(root.join("gradle/libs.versions.toml")).filter(|path| path.is_file());
    let (mut agp_version, mut kotlin_version) = version_catalog_path
        .as_deref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|content| parse_version_catalog_versions(&content))
        .unwrap_or((None, None));

    if let Some(build_path) = &root_build_file
        && let Ok(content) = std::fs::read_to_string(build_path)
    {
        if agp_version.is_none() {
            agp_version = parse_plugin_version(&content, "com.android.application")
                .or_else(|| parse_classpath_version(&content, "com.android.tools.build:gradle:"));
        }
        if kotlin_version.is_none() {
            kotlin_version = parse_plugin_version(&content, "org.jetbrains.kotlin.android")
                .or_else(|| parse_classpath_version(&content, "kotlin-gradle-plugin:"));
        }
    }

    let modules = parse_settings_modules(root);
    let android_app_modules = find_android_app_modules(root, &modules);
    if agp_version.is_none() || kotlin_version.is_none() {
        for mod_id in &modules {
            if let Some(build_file) = find_module_build_file(root, mod_id)
                && let Ok(content) = std::fs::read_to_string(build_file)
            {
                if agp_version.is_none() {
                    agp_version = parse_plugin_version(&content, "com.android.application");
                }
                if kotlin_version.is_none() {
                    kotlin_version = parse_plugin_version(&content, "org.jetbrains.kotlin.android");
                }
            }
        }
    }

    let has_wrapper = find_gradle_wrapper(root).is_some();

    Ok(GradleProjectInspection {
        root_path: root.to_path_buf(),
        settings_file,
        root_build_file,
        wrapper_properties,
        gradle_version,
        version_catalog_path,
        modules,
        android_app_modules,
        agp_version,
        kotlin_version,
        has_wrapper,
    })
}

/// Parse the Gradle distribution version from `gradle-wrapper.properties`.
pub fn parse_gradle_wrapper_version(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(url) = trimmed.strip_prefix("distributionUrl=")
            && let Some(idx) = url.find("gradle-")
        {
            let rest = &url[idx + "gradle-".len()..];
            let ver: String = rest
                .chars()
                .take_while(|c| {
                    c.is_ascii_digit() || *c == '.' || *c == '-' || c.is_ascii_alphabetic()
                })
                .collect();
            let cleaned = ver
                .trim_end_matches(".zip")
                .trim_end_matches("-bin")
                .trim_end_matches("-all")
                .trim_end_matches("-src")
                .to_string();
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
    }
    None
}

/// Extract AGP and Kotlin versions from a Gradle version catalog (`libs.versions.toml`).
pub fn parse_version_catalog_versions(content: &str) -> (Option<String>, Option<String>) {
    let mut agp = None;
    let mut kotlin = None;
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        Other,
        Versions,
        Plugins,
    }
    let mut section = Section::Other;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            section = match trimmed {
                "[versions]" => Section::Versions,
                "[plugins]" => Section::Plugins,
                _ => Section::Other,
            };
            continue;
        }
        if trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        if section == Section::Versions
            && let Some((key, val)) = trimmed.split_once('=')
        {
            let k = key.trim();
            if agp.is_none() && (k == "agp" || k == "androidGradlePlugin") {
                agp = extract_quoted_value(val);
            } else if kotlin.is_none()
                && matches!(k, "kotlin" | "kgp" | "kotlinPlugin" | "kotlin-android")
            {
                kotlin = extract_quoted_value(val);
            }
        } else if section == Section::Plugins
            && let Some(ver_idx) = trimmed.find("version")
        {
            let slice = &trimmed[ver_idx..];
            if agp.is_none() && trimmed.contains("com.android.application") {
                agp = extract_quoted_value(slice);
            } else if kotlin.is_none() && trimmed.contains("org.jetbrains.kotlin.android") {
                kotlin = extract_quoted_value(slice);
            }
        }
    }
    (agp, kotlin)
}

fn parse_classpath_version(content: &str, artifact_prefix: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("//")
            && let Some(idx) = trimmed.find(artifact_prefix)
        {
            let after = &trimmed[idx + artifact_prefix.len()..];
            let end = after
                .find(['"', '\'', ')', ' ', ','])
                .unwrap_or(after.len());
            let candidate = after[..end].trim();
            if !candidate.is_empty() && !candidate.starts_with('$') {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

fn parse_plugin_version(content: &str, plugin_id: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.contains(plugin_id)
            && let Some(idx) = trimmed.find("version")
        {
            return extract_quoted_value(&trimmed[idx..]);
        }
    }
    None
}

/// Persistent manager for registered Android projects.
#[derive(Debug, Clone)]
pub struct ProjectManager {
    db: Option<Database>,
}

impl ProjectManager {
    pub fn new(db: Option<Database>) -> Self {
        Self { db }
    }

    pub fn register_project(&self, root: &Path) -> Result<Project, ProjectError> {
        let project = inspect_project(root)?;
        if let Some(db) = &self.db {
            db.upsert_project(&project)?;
        }
        Ok(project)
    }

    pub fn create_and_register(&self, req: &NewProjectRequest) -> Result<Project, ProjectError> {
        let project = create_android_project(req)?;
        if let Some(db) = &self.db {
            db.upsert_project(&project)?;
        }
        Ok(project)
    }

    pub fn list_recent(&self, limit: usize) -> Vec<Project> {
        let Some(db) = &self.db else {
            return Vec::new();
        };
        db.list_recent_projects(limit).unwrap_or_default()
    }

    pub fn get_by_id(&self, id: Uuid) -> Option<Project> {
        self.list_recent(200).into_iter().find(|p| p.id == id)
    }

    pub fn remove_project(&self, id: Uuid) -> Result<(), ProjectError> {
        if let Some(db) = &self.db {
            db.remove_project(id)?;
        }
        Ok(())
    }
}

fn validate_project_name(name: &str) -> Result<(), ProjectError> {
    if name.is_empty() || name.len() > 120 {
        return Err(ProjectError::InvalidInput(
            "project name must be between 1 and 120 characters".to_string(),
        ));
    }
    if name == "."
        || name == ".."
        || name.contains("..")
        || name.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '/' | '\\' | ':' | '*' | '?' | '"' | '\'' | '<' | '>' | '|'
                )
        })
    {
        return Err(ProjectError::InvalidInput(
            "project name contains forbidden path or quote characters".to_string(),
        ));
    }
    Ok(())
}

fn validate_package_name(pkg: &str) -> Result<(), ProjectError> {
    let segments: Vec<&str> = pkg.split('.').collect();
    if segments.len() < 2 {
        return Err(ProjectError::InvalidInput(
            "package name must be a valid reverse-domain identifier (e.g. com.example.app)"
                .to_string(),
        ));
    }
    for seg in segments {
        let mut chars = seg.chars();
        let Some(first) = chars.next() else {
            return Err(ProjectError::InvalidInput(
                "package name cannot contain empty segments".to_string(),
            ));
        };
        if !(first.is_ascii_alphabetic() || first == '_')
            || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(ProjectError::InvalidInput(format!(
                "invalid package segment '{seg}': use ASCII letters, digits, or '_'"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_modules_and_sdk_levels() {
        let settings = "rootProject.name = \"Demo\"\ninclude(\":app\", \":core:network\")\ninclude ':feature:home'\n";
        assert_eq!(
            parse_modules_from_text(settings),
            vec![":app", ":core:network", ":feature:home"]
        );
        assert_eq!(extract_u32("compileSdk = 35"), Some(35));
        assert_eq!(extract_u32("minSdkVersion 24"), Some(24));
    }

    #[test]
    fn creates_and_inspects_real_kotlin_project() {
        let tmp = std::env::temp_dir().join(format!("droidforge_test_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).expect("create temp dir");
        let req = NewProjectRequest {
            parent_dir: tmp.clone(),
            name: "MyAndroidApp".to_string(),
            package_name: "com.example.myandroidapp".to_string(),
            min_sdk: 24,
            target_sdk: 35,
            use_kotlin: true,
        };
        let proj = create_android_project(&req).expect("create project");
        assert!(proj.is_android_project);
        assert_eq!(
            proj.application_id.as_deref(),
            Some("com.example.myandroidapp")
        );
        assert_eq!(proj.compile_sdk, Some(35));
        assert_eq!(proj.min_sdk, Some(24));
        assert_eq!(proj.modules, vec![":app".to_string()]);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn rejects_path_traversal_and_invalid_packages() {
        let tmp = std::env::temp_dir();
        let bad_name = NewProjectRequest {
            parent_dir: tmp.clone(),
            name: "../evil".to_string(),
            package_name: "com.example.ok".to_string(),
            min_sdk: 24,
            target_sdk: 35,
            use_kotlin: true,
        };
        assert!(matches!(
            create_android_project(&bad_name),
            Err(ProjectError::InvalidInput(_))
        ));

        let bad_pkg = NewProjectRequest {
            parent_dir: tmp,
            name: "ValidName".to_string(),
            package_name: "com.example..bad".to_string(),
            min_sdk: 24,
            target_sdk: 35,
            use_kotlin: true,
        };
        assert!(matches!(
            create_android_project(&bad_pkg),
            Err(ProjectError::InvalidInput(_))
        ));
    }

    #[test]
    fn parses_wrapper_and_version_catalog_metadata() {
        let wrapper =
            "distributionUrl=https\\://services.gradle.org/distributions/gradle-8.11.1-bin.zip\n";
        assert_eq!(
            parse_gradle_wrapper_version(wrapper).as_deref(),
            Some("8.11.1")
        );

        let catalog = "[versions]\nagp = \"8.7.3\"\nkotlin = \"2.0.21\"\n\n[plugins]\n";
        let (agp, kt) = parse_version_catalog_versions(catalog);
        assert_eq!(agp.as_deref(), Some("8.7.3"));
        assert_eq!(kt.as_deref(), Some("2.0.21"));
    }

    #[test]
    fn inspects_gradle_project_with_app_module() {
        let tmp = std::env::temp_dir().join(format!("droidforge_gsync_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).expect("create temp dir");
        let req = NewProjectRequest {
            parent_dir: tmp.clone(),
            name: "SyncSample".to_string(),
            package_name: "com.example.syncsample".to_string(),
            min_sdk: 24,
            target_sdk: 35,
            use_kotlin: true,
        };
        let proj = create_android_project(&req).expect("create sample");
        let insp = inspect_gradle_project(&proj.root_path).expect("inspect gradle");
        assert!(insp.settings_file.is_some());
        assert!(insp.root_build_file.is_some());
        assert_eq!(insp.android_app_modules, vec![":app".to_string()]);
        assert_eq!(insp.agp_version.as_deref(), Some("8.7.3"));
        assert_eq!(insp.kotlin_version.as_deref(), Some("2.0.21"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn inspects_nested_multi_module_groovy_and_version_catalog_project() {
        let tmp = std::env::temp_dir().join(format!("droidforge_multimod_{}", Uuid::new_v4()));
        std::fs::create_dir_all(tmp.join("gradle")).expect("gradle dir");
        std::fs::create_dir_all(tmp.join("mobile/app/src/main/kotlin")).expect("app dir");
        std::fs::create_dir_all(tmp.join("core/network")).expect("core dir");

        std::fs::write(
            tmp.join("settings.gradle"),
            "// comment: include ':ignored'\ninclude(\n  ':core:network',\n  ':mobile:app'\n)\n",
        )
        .expect("settings");
        std::fs::write(
            tmp.join("build.gradle"),
            "buildscript {\n  dependencies {\n    classpath 'com.android.tools.build:gradle:8.7.2'\n  }\n}\n",
        )
        .expect("root build");
        std::fs::write(
            tmp.join("gradle/libs.versions.toml"),
            "[versions]\nkotlin = \"2.0.21\"\n",
        )
        .expect("catalog");
        std::fs::write(
            tmp.join("mobile/app/build.gradle"),
            "apply plugin: 'com.android.application'\nandroid {\n  namespace 'com.acme.nested'\n  compileSdk 35\n  defaultConfig {\n    applicationId 'com.acme.nested'\n    minSdk 26\n    targetSdk 35\n  }\n}\n",
        )
        .expect("nested app build");
        std::fs::write(
            tmp.join("core/network/build.gradle"),
            "apply plugin: 'com.android.library'\n",
        )
        .expect("lib build");

        let project = inspect_project(&tmp).expect("inspect project");
        assert_eq!(project.modules, vec![":core:network", ":mobile:app"]);
        assert_eq!(project.application_id.as_deref(), Some("com.acme.nested"));
        assert_eq!(project.compile_sdk, Some(35));
        assert_eq!(project.min_sdk, Some(26));

        let insp = inspect_gradle_project(&tmp).expect("inspect gradle");
        assert_eq!(insp.modules, vec![":core:network", ":mobile:app"]);
        assert_eq!(insp.android_app_modules, vec![":mobile:app"]);
        assert_eq!(insp.agp_version.as_deref(), Some("8.7.2"));
        assert_eq!(insp.kotlin_version.as_deref(), Some("2.0.21"));
        assert!(!insp.has_wrapper);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn resolves_nested_capacitor_android_monorepo_root() {
        let tmp = std::env::temp_dir().join(format!("droidforge_monorepo_{}", Uuid::new_v4()));
        let android_dir = tmp.join("client/android");
        std::fs::create_dir_all(android_dir.join("app/src/main/java/app/demo")).expect("mkdirs");
        std::fs::write(android_dir.join("settings.gradle"), "include ':app'\n").expect("settings");
        std::fs::write(android_dir.join("build.gradle"), "buildscript {}\n").expect("root build");
        std::fs::write(android_dir.join("gradlew.bat"), "@echo off\r\n").expect("gradlew");
        std::fs::write(android_dir.join("gradlew"), "#!/bin/sh\n").expect("gradlew sh");
        std::fs::write(
            android_dir.join("app/build.gradle"),
            "apply plugin: 'com.android.application'\nandroid {\n  namespace \"app.whispernote.notes\"\n  compileSdk 35\n  defaultConfig {\n    applicationId \"app.whispernote.notes\"\n  }\n}\n",
        )
        .expect("app build");
        std::fs::write(
            android_dir.join("app/src/main/java/app/demo/MainActivity.java"),
            "public class MainActivity {}\n",
        )
        .expect("java");

        assert_eq!(resolve_gradle_root(&tmp), android_dir);
        let proj = inspect_project(&tmp).expect("inspect monorepo");
        assert!(proj.is_android_project);
        assert_eq!(proj.root_path, tmp);
        assert!(proj.gradle_wrapper_path.is_some());
        assert_eq!(
            proj.application_id.as_deref(),
            Some("app.whispernote.notes")
        );
        assert_eq!(proj.language, ProjectLanguage::Java);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
