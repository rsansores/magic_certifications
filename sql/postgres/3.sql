-- magic_certifications, schema version 3: the certificates claimed
-- enrollments were issued, and what the public registry reads of them.

CREATE TABLE magic_certifications.certificates (
    id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    number        text NOT NULL UNIQUE
                  CHECK (number ~ '^[0-9A-HJKMNP-TV-Z]{3}-[0-9A-HJKMNP-TV-Z]{3}-[0-9A-HJKMNP-TV-Z]{3}$'),
    enrollment_id bigint NOT NULL UNIQUE REFERENCES magic_certifications.enrollments (id),
    holder        text NOT NULL CHECK (holder <> ''),
    search        text NOT NULL,
    title         text NOT NULL,
    issued_on     date NOT NULL,
    expires_on    date NOT NULL CHECK (expires_on > issued_on),
    listed_at     timestamptz,
    revoked_at    timestamptz,
    revocation    text CHECK (revocation <> ''),
    CHECK ((revoked_at IS NULL) = (revocation IS NULL))
);
COMMENT ON TABLE magic_certifications.certificates IS
    'A certificate, issued to the learner of an enrollment whose grade certified: never deleted, so that its number is never issued again, and never changed once revoked (refuse_certificate_change).';
COMMENT ON COLUMN magic_certifications.certificates.id IS 'The certificate, as the application names it.';
COMMENT ON COLUMN magic_certifications.certificates.number IS
    'Its number, unique: nine of 0-9 and A-Z but I, L, O and U in three groups of three, the last checking the others.';
COMMENT ON COLUMN magic_certifications.certificates.enrollment_id IS
    'The enrollment that certified, which has one certificate at most: its learner holds it, its grade is the one certified.';
COMMENT ON COLUMN magic_certifications.certificates.holder IS 'The holder''s name, as it is printed.';
COMMENT ON COLUMN magic_certifications.certificates.search IS
    'The holder''s name as the registry is searched: lowercase, without accents, its spaces one.';
COMMENT ON COLUMN magic_certifications.certificates.title IS
    'The title of the course, as the version the enrollment took has it.';
COMMENT ON COLUMN magic_certifications.certificates.issued_on IS 'The day it was issued.';
COMMENT ON COLUMN magic_certifications.certificates.expires_on IS
    'The last day it is valid: the course''s months of validity after the day it was issued.';
COMMENT ON COLUMN magic_certifications.certificates.listed_at IS
    'When its holder agreed to be listed in the public registry; null while they do not.';
COMMENT ON COLUMN magic_certifications.certificates.revoked_at IS 'When it was revoked; null while it is not.';
COMMENT ON COLUMN magic_certifications.certificates.revocation IS 'Why it was revoked; null while it is not.';

-- The public registry: what is listed, in the order it is listed.
CREATE INDEX certificates_listed ON magic_certifications.certificates (search, number)
    WHERE listed_at IS NOT NULL AND revoked_at IS NULL;

-- A certificate is never deleted, so its number is never issued again, and
-- a revoked one never changes again: whoever writes.
CREATE FUNCTION magic_certifications.refuse_certificate_change() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'certificate % is never deleted, so that its number is never issued again',
            OLD.number
            USING ERRCODE = 'MCP02';
    END IF;
    IF OLD.revoked_at IS NOT NULL THEN
        RAISE EXCEPTION 'certificate % was revoked, and a revoked certificate never changes again',
            OLD.number
            USING ERRCODE = 'MCP02';
    END IF;
    RETURN NEW;
END
$$;
COMMENT ON FUNCTION magic_certifications.refuse_certificate_change() IS
    'Refuses, with SQLSTATE MCP02, a delete of a certificate, or an update of a revoked one.';

CREATE TRIGGER certificates_never_deleted_nor_changed_once_revoked
    BEFORE UPDATE OR DELETE ON magic_certifications.certificates
    FOR EACH ROW EXECUTE FUNCTION magic_certifications.refuse_certificate_change();

CREATE FUNCTION magic_certifications.refuse_certificates_truncate() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT FROM magic_certifications.certificates) THEN
        RAISE EXCEPTION 'a certificate is never deleted, so that its number is never issued again'
            USING ERRCODE = 'MCP02';
    END IF;
    RETURN NULL;
END
$$;
COMMENT ON FUNCTION magic_certifications.refuse_certificates_truncate() IS
    'Refuses, with SQLSTATE MCP02, a truncate of the certificates while one is issued.';

CREATE TRIGGER certificates_never_truncated
    BEFORE TRUNCATE ON magic_certifications.certificates
    FOR EACH STATEMENT EXECUTE FUNCTION magic_certifications.refuse_certificates_truncate();
