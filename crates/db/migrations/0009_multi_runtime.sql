-- CPanelRust 0009: Multi-Runtime Support (WordPress, Node.js, Rust, Python, PHP, Static, Proxy)

ALTER TABLE sites DROP CONSTRAINT IF EXISTS sites_runtime_type_check;
ALTER TABLE sites
    ADD CONSTRAINT sites_runtime_type_check
    CHECK (runtime_type IN ('static', 'php', 'wordpress', 'nodejs', 'rust', 'python', 'proxy'));
