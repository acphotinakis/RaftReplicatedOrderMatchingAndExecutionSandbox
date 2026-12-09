# Ensure TeX binaries are available in PATH
export PATH := /Library/TeX/texbin:$(PATH)

# Base build directory
BASE_BUILD_DIR ?= build

# Target file (default: main.tex)
# Pass a custom file via: make FILE=main.tex or make FILE=document
FILE ?= Photinakis_Andrew_Report.tex
.DEFAULT_GOAL := all

# Strip the .tex extension to get a clean target name (e.g., "paper")
TARGET = $(basename $(FILE))

# Dedicated output directory per document (e.g., build/paper)
TARGET_OUT_DIR = $(BASE_BUILD_DIR)/$(TARGET)

.PHONY: all clean clean-target clean-all view FORCE

# Default target: compile the designated document into its own directory
all: $(TARGET_OUT_DIR)/$(TARGET).pdf

# Always invoke latexmk: it owns dependencies on included sections, .bib, and
# class/style files. -g also makes the resulting PDF/log freshness unambiguous.
FORCE:

$(TARGET_OUT_DIR)/$(TARGET).pdf: $(TARGET).tex FORCE | $(TARGET_OUT_DIR)
	latexmk -g -pdf -interaction=nonstopmode -halt-on-error -file-line-error -outdir=$(TARGET_OUT_DIR) $<

# Create the specific sub-build directory if it doesn't exist
$(TARGET_OUT_DIR):
	mkdir -p $(TARGET_OUT_DIR)

# Remove intermediate artifacts (.aux, .log, .fls) for the current target only
clean:
	latexmk -outdir=$(TARGET_OUT_DIR) -c $(TARGET).tex

# Delete only this document's build folder
clean-target:
	rm -rf $(TARGET_OUT_DIR)

# Delete the entire base build directory and all document subfolders
clean-all:
	rm -rf $(BASE_BUILD_DIR)

# Open the compiled PDF in macOS Preview
view: $(TARGET_OUT_DIR)/$(TARGET).pdf
	open $<
