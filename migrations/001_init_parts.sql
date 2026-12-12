CREATE TABLE IF NOT EXISTS parts (
    id SERIAL PRIMARY KEY,
    sku VARCHAR(64) UNIQUE NOT NULL,
    name VARCHAR(255) NOT NULL,
    category VARCHAR(64) NOT NULL,
    specs VARCHAR(255) NOT NULL,
    price_grosze BIGINT NOT NULL CHECK (price_grosze >= 0),
    stock_available INTEGER NOT NULL CHECK (stock_available >= 0),
    stock_reserved INTEGER NOT NULL DEFAULT 0 CHECK (stock_reserved >= 0)
);

-- Seed initial rhythm controller hardware (ignored if SKU already exists)
INSERT INTO parts (sku, name, category, specs, price_grosze, stock_available)
VALUES
    ('BTN-SANWA-60', 'Sanwa OBSA-60UK Square Button', 'buttons', '60x60mm, smoke plunger', 6500, 14),
    ('SW-OMRON-50G', 'Omron D2MV-01-1C3 Microswitch', 'switches', '0.49N (50g) actuation force', 1450, 48),
    ('PCB-RP2040-SDVX', 'RP2040 Rhythm Controller PCB', 'electronics', 'USB-C, 1000Hz polling, 7-key + 2 encoders', 12000, 5),
    ('ENC-COPAL-24', 'Optical Rotary Encoder 24 PPR', 'electronics', '5V quadrature output, 6mm shaft', 8900, 9),
    ('CASE-ACRYLIC-SDVX', 'Laser-Cut Acrylic Enclosure Kit', 'enclosures', '5mm matte black cast acrylic + M3 standoffs', 18500, 3)
ON CONFLICT (sku) DO NOTHING;
