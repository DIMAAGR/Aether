import com.android.tools.smali.dexlib2.*;

import com.android.tools.smali.dexlib2.dexbacked.DexBackedDexFile;
import com.android.tools.smali.dexlib2.iface.instruction.ReferenceInstruction;
import com.android.tools.smali.dexlib2.iface.reference.MethodReference;
import java.util.*;
import java.util.zip.*;
import java.io.*;

// Android SDK dexlib2. No guest class loading. Emit only platform calls and class names.
class Calls {
 public static void main(String[] args) throws Exception {
  for(String arg: args) {
   try(var zip=new ZipFile(arg);var out=new PrintWriter(new File(arg).getName()+".calls.tmp")){
    boolean framework=arg.endsWith(".jar");
    var methods=new TreeSet<String>();
    int dex=0;
    for(var entry:Collections.list(zip.entries())){
     if(!entry.getName().matches("classes[0-9]*\\.dex"))continue;
     if(entry.getSize()>128L<<20) throw new IOException("large dex");
     var file=DexBackedDexFile.fromInputStream(Opcodes.forApi(35),new BufferedInputStream(zip.getInputStream(entry)));
     dex++;
     for(var cls:file.getClasses()){
      if(!framework)out.println(cls.getType());
      for(var method:cls.getMethods()){
       var code=method.getImplementation();if(code==null) continue;
       String caller=method.toString();
       for(var op:code.getInstructions()){
        if(op instanceof ReferenceInstruction ref && ref.getReferenceType()==ReferenceType.METHOD &&
           ref.getReference() instanceof MethodReference m){
         var c=m.getDefiningClass();
         if(framework){
          if(cls.getType().endsWith("$Stub$Proxy;") && c.equals("Landroid/os/IBinder;") && m.getName().equals("transact")){
           out.println("!"+caller.replace("$Stub$Proxy;",";"));
          } else if((c.startsWith("Landroid/")||c.startsWith("Lcom/android/")) && (cls.getType().equals(c)||c.substring(c.lastIndexOf('/')+1).startsWith("I"))) out.println(caller+" "+m);
         } else if(c.startsWith("Landroid/")||c.startsWith("Ljava/net/")||c.startsWith("Ljavax/net/")||c.startsWith("Ljava/io/")||c.startsWith("Ljava/nio/"))
          methods.add(m.toString());
        }
       }
      }
     }
    }
    for(var m:methods)out.println("@"+m);
    out.println("#"+dex);
    if(out.checkError())throw new IOException("write");
   } catch(Exception e){System.err.println(arg+" "+e); continue;}
   if(!new File(new File(arg).getName()+".calls.tmp").renameTo(new File(new File(arg).getName()+".calls")))throw new IOException("rename");
   System.out.println(arg);
  }
 }
}
