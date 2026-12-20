# LaTeX -> PDF via tectonic. Output goes to ../target/paper, which the
# repository .gitignore already covers (**/target/).
#
#   make            -> ../target/paper/meta.pdf
#   make open       build and view

OUT     := ../target/paper
SOURCES := meta.tex refs.bib $(wildcard sections/*.tex)

.PHONY: paper open clean
paper: $(OUT)/meta.pdf

$(OUT)/meta.pdf: $(SOURCES)
	@mkdir -p $(OUT)
	tectonic --outdir $(OUT) meta.tex

open: paper
	open $(OUT)/meta.pdf

clean:
	rm -rf $(OUT)
