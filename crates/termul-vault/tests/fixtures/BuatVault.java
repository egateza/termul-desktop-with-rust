import dev.egateza.termul.vault.Argon2Params;
import dev.egateza.termul.vault.DpapiKeyProtector;
import dev.egateza.termul.vault.FileCredentialVault;
import dev.egateza.termul.vault.SecretType;
import java.nio.file.Path;
import java.util.UUID;

/**
 * Pembuat vault-java.bin memakai kode versi Java. Semua secret di sini palsu.
 *
 * java -cp "<vault/target/classes>;<core/target/classes>;<bcprov>;<slf4j-api>;<jna>;<jna-platform>" BuatVault.java <folder>
 *
 * Juga menghasilkan vault-java.bin.dpapi, yang hanya bisa dibuka akun Windows pembuatnya dan tidak ikut di-commit.
 */
class BuatVault {
    public static void main(String[] args) {
        var a = UUID.fromString("0f8fad5b-d9cb-469f-a165-70867728950e");
        var b = UUID.fromString("7c9e6679-7425-40de-944b-e07fc1f90ae7");
        var vault = new FileCredentialVault(Path.of(args[0], "vault-java.bin"), Argon2Params.defaults(),
                new DpapiKeyProtector());
        vault.create("master-palsu-é".toCharArray());
        vault.put(a, SecretType.LOGIN_PASSWORD, "login-palsu".toCharArray());
        vault.put(a, SecretType.KEY_PASSPHRASE, "passphrase palsu".toCharArray());
        vault.put(a, SecretType.SUDO_PASSWORD, "sudo-pässwörd-日本-😀".toCharArray());
        vault.put(b, SecretType.ROOT_PASSWORD, "root-palsu!".toCharArray());
        vault.setRememberOnThisPc(true);
    }
}
