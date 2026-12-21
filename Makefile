RUST_VERSION=1.100.1
DOCKER_TAG=$(shell git describe --tags --match 'v[0-9]*')
DOCKER_TEMPLATES:=$(wildcard *.Dockerfile.template)
DOCKER_FILES=$(DOCKER_TEMPLATES:%.template=%)
DOCKER_IMAGES=$(DOCKER_FILES:%.Dockerfile=%)
DOCKER_DEFAULT=alpine
DOCKER_NAMESPACE?=cloudinvoke
PREFIX?=/usr/local
MANDIR?=$(PREFIX)/share/man
DESTDIR?=
MAN_FEATURES?=--all-features

.PHONY: help
help: # Show available `make` commands
	@awk -F'#' '\
	BEGIN{n=split("$(DOCKER_IMAGES)", docker_images, " ")} \
	/^[%a-z][.A-Za-z0-9]+/ { \
		if (NF > 1) { \
			sub(/:[^#]*/, ""); \
			if ($$1 ~ /%/ && $$1 ~ /[Dd]ocker/) { \
				line=$$0; \
				for (i=1; i<=n; ++i) { \
					$$0 = line; \
					gsub(/%/, docker_images[i]); \
					printf("%-25s %s\n", $$1, $$2) \
				} \
			} else { \
				printf("%-25s %s\n", $$1, $$2) \
			} \
		} \
	}\
	/^##/ { printf("\n") }' Makefile

##
.PRECIOUS: %.Dockerfile
%.Dockerfile: %.Dockerfile.template # Generate the % Dockerfile from the template
	sed 's/%%RUST_VERSION%%/$(RUST_VERSION)/g; s/%%BUILD_VERSION%%/$(DOCKER_TAG)/g' $< > $@

##
.PHONY: docker-%
docker-image-%: %.Dockerfile # Build the % docker image
	docker build -t $(DOCKER_NAMESPACE)/unftp:$(DOCKER_TAG)-$* -f $< .

##
.PHONY: docker-run-%
docker-run-%: docker-image-% # Run the % docker image in the foreground
	@echo docker run -ti --rm --net host --init $@


##
.PHONY: docker-image
docker-image: $(DOCKER_DEFAULT).Dockerfile # Build the default docker image
	docker build -t $(DOCKER_NAMESPACE)/unftp:$(DOCKER_TAG)-$(DOCKER_DEFAULT) -f $(DOCKER_DEFAULT).Dockerfile .

.PHONY: docker-run
docker-run: docker-image # Run the default docker image in the foreground
	docker run -ti --rm --net host --init $(DOCKER_NAMESPACE)/unftp:$(DOCKER_TAG)-$(DOCKER_DEFAULT)

.PHONY: docker-list
docker-list: # List the available docker images
	@echo $(DOCKER_IMAGES)

##
.PHONY: image-tag
image-tag: # Prints the tag that will be used for docker images
	@echo $(DOCKER_TAG)

.PHONY: test-e2e
test-e2e: # Run FTP and FTPS interoperability tests with real clients
	cargo test --locked --test e2e --no-default-features --features auth_jsonfile,usr_rest -- --ignored --nocapture

.PHONY: test-ldap
test-ldap: # Run unFTP against OpenLDAP and verify FTPS transfers with lftp
	python3 scripts/test-ldap.py

.PHONY: pr-prep
pr-prep: # Runs checks to ensure you're ready for a pull request
	cargo fmt --all -- --check
	cargo clippy --all-features --workspace -- -D warnings
	cargo test --verbose  --workspace --all --all-features
	cargo doc  --workspace --all-features --no-deps
	cargo build --verbose  --workspace --all --all-features
	cargo build --examples --workspace --all-features
	$(MAKE) check-man

.PHONY: man
man: # Generate target/man/unftp.8 (all features by default)
	cargo run --locked --example manpage $(MAN_FEATURES) -- target/man/unftp.8

.PHONY: check-man
check-man: man # Validate and render the manual (requires mandoc)
	mandoc -T lint -W warning target/man/unftp.8
	mandoc -T ascii target/man/unftp.8 > target/man/unftp.txt

.PHONY: install-man
install-man: # Install the generated manual; run make man first
	install -d "$(DESTDIR)$(MANDIR)/man8"
	install -m 644 target/man/unftp.8 "$(DESTDIR)$(MANDIR)/man8/unftp.8"

.PHONY: publish
publish: # Publishes to crates.io
	cargo publish --verbose --features rest_auth,jsonfile_auth,cloud_storage

.PHONY: site-preview
site-preview: # Previews the documentation for Github Pages and Netlify
	doctave serve

.PHONY: site
site: # Publishes the documentation to Netlify
	@./scripts/publish-site.sh

.PHONY: clean
clean: # Removes generated files
	cargo clean
	rm -rf release
	rm -f *.Dockerfile
	rm -rf site
