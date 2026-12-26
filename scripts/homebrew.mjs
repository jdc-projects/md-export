// Writes the Homebrew formula of a release: bun scripts/homebrew.mjs <version> <its SHA256SUMS> > md-export.rb
import { readFileSync } from "node:fs";

const [version, sums] = process.argv.slice(2);
if (!sums) throw new Error("needs a version and the release's SHA256SUMS");
const known = new Map(
  readFileSync(sums, "utf8")
    .trim()
    .split("\n")
    .map((line) => line.split("  ").reverse()),
);

function source(target, indent) {
  const name = `md-export-${version}-${target}.tar.gz`;
  const sum = known.get(name);
  if (!sum) throw new Error(`the release has no ${name}`);
  return [
    `url "https://github.com/jdc-projects/md-export/releases/download/v${version}/${name}"`,
    `sha256 "${sum}"`,
  ].join(`\n${" ".repeat(indent)}`);
}

process.stdout
  .write(`# Written by md-export's release workflow. Change scripts/homebrew.mjs there instead.
class MdExport < Formula
  desc "Convert Markdown to PDF, with Mermaid diagrams"
  homepage "https://md-export.jdc-projects.dev/"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    depends_on arch: :arm64
    on_arm do
      ${source("aarch64-apple-darwin", 6)}
    end
  end

  on_linux do
    on_arm do
      ${source("aarch64-unknown-linux-gnu", 6)}
    end
    on_intel do
      ${source("x86_64-unknown-linux-gnu", 6)}
    end
  end

  def install
    # It finds its plugins and Bun beside the real program.
    libexec.install Dir["*"]
    bin.install_symlink libexec/"md-export"
  end

  test do
    assert_equal "md-export #{version}", shell_output("#{bin}/md-export --version").strip
    (testpath/"page.md").write <<~MARKDOWN
      # Page

      \`\`\`mermaid
      graph LR; a --> b
      \`\`\`
    MARKDOWN
    system bin/"md-export", "convert", "page.md"
    assert_equal "%PDF-", (testpath/"page.pdf").binread(5)
  end
end
`);
