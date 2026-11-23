-- Each campaign's game system (0 = D&D 5e, 1 = Bicorne), fixed at creation.
ALTER TABLE campaigns ADD COLUMN system INTEGER NOT NULL DEFAULT 0;
