# ARA 446 — Moinho

.PHONY: build test demo serve grafico check clean

build:
	cargo build --release

test:
	cargo test

demo: build
	./bin/ara446 demo

serve: build
	./bin/ara446 serve

grafico: build
	./bin/ara446 grafico assets/grafico.svg

check: test grafico
	./bin/ara446 grafico /tmp/grafico-446.svg
	diff assets/grafico.svg /tmp/grafico-446.svg

clean:
	cargo clean
