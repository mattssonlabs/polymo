//! Languages and rules that a repo adds itself.

mod support;

use support::Repo;

/// Elixir, in 25 lines of Python.
const ELIXIR: &str = r#"
import glob, json, os, re, sys

question = json.load(sys.stdin)

def read(folder):
    with open(f"{folder}/mix.exs") as file:
        return file.read()

def find_projects():
    for file in glob.glob("*/*/mix.exs"):
        folder = os.path.dirname(file)
        name = re.search(r"app: :(\w+)", read(folder))[1]
        version = re.search(r'version: "(.+?)"', read(folder))[1]
        dependencies = re.findall(r'{:(\w+), path:', read(folder))
        yield {"path": folder, "name": name, "version": version, "dependencies": dependencies}

answer = None
if question["method"] == "findProjects":
    answer = list(find_projects())
elif question["method"] == "writeVersions":
    for release in question["releases"]:
        folder, version = release["project"]["path"], release["version"]
        content = re.sub(r'version: ".+?"', f'version: "{version}"', read(folder))
        with open(f"{folder}/mix.exs", "w") as file:
            file.write(content)
print(json.dumps(answer))
"#;

const NO_SHOUTING: &str = r#"
import json, sys

changes = json.load(sys.stdin)["changes"]
print(json.dumps([
    {"message": f"{change['file']} is shouting.", "help": "Use lowercase."}
    for change in changes if change["isNew"] and change["description"].isupper()
]))
"#;

#[test]
fn a_repo_can_add_a_language_and_a_rule() {
    let repo = Repo::new();
    repo.write("tools/elixir.py", ELIXIR);
    repo.write("tools/no_shouting.py", NO_SHOUTING);
    repo.write(
        "polymo.toml",
        r#"
[scripts]
elixir = { command = ["python3", "tools/elixir.py"] }

[dependencies]
"@workspace/web" = ["mailer"]

[release]
rules = ["notes-list-dependents", { command = ["python3", "tools/no_shouting.py"] }]
"#,
    );
    let module = "def project, do: [app: :mailer, version: \"0.1.0\", deps: []]\n";
    repo.write("packages/mailer/mix.exs", module);
    let module = "def project, do: [app: :shop, version: \"1.0.0\", deps: [{:mailer, path: \"../../packages/mailer\"}]]\n";
    repo.write("apps/shop/mix.exs", module);
    repo.commit();

    repo.git("switch -q -c feature");
    repo.note("one", "mailer: minor\nshop: none\n\"@workspace/web\": none", "FASTER");
    repo.polymo_fails("release validate", "one.md is shouting. Use lowercase.");
    repo.note("one", "mailer: minor\nshop: none\n\"@workspace/web\": none", "Faster");
    repo.polymo_passes("release validate");
    repo.polymo_passes("release version");
    assert!(repo.read("packages/mailer/mix.exs").contains("version: \"0.2.0\""));
    assert!(repo.read("apps/shop/mix.exs").contains("version: \"1.0.1\""));
    assert!(repo.read("packages/mailer/CHANGELOG.md").contains("- Faster"));
    assert!(repo.read("apps/web/package.json").contains("\"version\": \"1.0.1\""));
}
