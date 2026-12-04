/* ModelFS read-only FUSE 3 adapter. The engine is the sole model interpreter.
 * No shell is invoked. Each open captures a private byte snapshot.
 * Linux only; the guest runs as root and uses a local store. */
#define FUSE_USE_VERSION 31
#include <fuse3/fuse.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

static const char *db;
static const char *core="/bin/mbos-core";
struct snapshot { char *bytes; size_t len; };
#define LIMIT (16u*1024u*1024u)

static int collect(const char *cmd,const char *arg,struct snapshot *s) {
    int fd[2], status=0, err=0; pid_t pid;
    s->bytes=NULL;s->len=0;
    if(pipe(fd)) return -errno;
    pid=fork();
    if(pid<0){err=errno;close(fd[0]);close(fd[1]);return -err;}
    if(pid==0){
        close(fd[0]);
        if(dup2(fd[1],STDOUT_FILENO)<0) _exit(126);
        close(fd[1]);
        int null=open("/dev/null",O_WRONLY);
        if(null>=0){(void)dup2(null,STDERR_FILENO);close(null);}
        if(arg) execl(core,core,db,cmd,arg,(char*)NULL);
        else execl(core,core,db,cmd,(char*)NULL);
        _exit(127);
    }
    close(fd[1]);
    char buf[8192]; ssize_t n;
    for(;;){
        n=read(fd[0],buf,sizeof(buf));
        if(n<0&&errno==EINTR)continue;
        if(n<0){err=errno;break;}
        if(!n)break;
        if(s->len+(size_t)n>LIMIT){err=EFBIG;break;}
        char *p=realloc(s->bytes,s->len+(size_t)n+1);
        if(!p){err=ENOMEM;break;}
        s->bytes=p;memcpy(p+s->len,buf,(size_t)n);s->len+=(size_t)n;
    }
    close(fd[0]);
    pid_t w;
    do { w=waitpid(pid,&status,0); } while(w<0&&errno==EINTR);
    if(w<0&&!err)err=errno;
    if(!err&&(!WIFEXITED(status)||WEXITSTATUS(status)))err=EIO;
    if(err){free(s->bytes);s->bytes=NULL;return -err;}
    if(!s->bytes){s->bytes=calloc(1,1);if(!s->bytes)return -ENOMEM;}
    s->bytes[s->len]=0;return 0;
}
static int exists(const char *path){
    if(path[0]!='/'||!path[1]||strchr(path+1,'/'))return -ENOENT;
    struct snapshot list;
    int e=collect("fs-list",NULL,&list);
    if(e)return e;
    int found=0;char *save=NULL;
    for(char *n=strtok_r(list.bytes,"\n",&save);n;n=strtok_r(NULL,"\n",&save))
        if(!strcmp(n,path+1)){found=1;break;}
    free(list.bytes);return found?0:-ENOENT;
}
static int attributes(const char *path,struct stat *st,struct fuse_file_info *fi){
    memset(st,0,sizeof(*st));
    if(!strcmp(path,"/")){st->st_mode=S_IFDIR|0555;st->st_nlink=2;return 0;}
    struct snapshot tmp,*s=&tmp;int e;
    if(fi&&fi->fh)s=(struct snapshot*)(uintptr_t)fi->fh;
    else {if((e=exists(path)))return e;if((e=collect("fs-read",path+1,s)))return e;}
    st->st_mode=S_IFREG|0444;st->st_nlink=1;st->st_size=(off_t)s->len;
    if(s==&tmp)free(tmp.bytes);
    return 0;
}
static int listing(const char *path,void *buf,fuse_fill_dir_t fill,off_t offset,
                   struct fuse_file_info *fi,enum fuse_readdir_flags flags){
    (void)offset;(void)fi;(void)flags;
    if(strcmp(path,"/"))return -ENOENT;
    struct snapshot list;int e=collect("fs-list",NULL,&list);if(e)return e;
    fill(buf,".",NULL,0,0);fill(buf,"..",NULL,0,0);
    char *save=NULL;
    for(char *n=strtok_r(list.bytes,"\n",&save);n;n=strtok_r(NULL,"\n",&save))
        if(fill(buf,n,NULL,0,0))break;
    free(list.bytes);return 0;
}
static int open_file(const char *path,struct fuse_file_info *fi){
    if((fi->flags&O_ACCMODE)!=O_RDONLY)return -EROFS;
    int e=exists(path);if(e)return e;
    struct snapshot *s=calloc(1,sizeof(*s));if(!s)return -ENOMEM;
    if((e=collect("fs-read",path+1,s))){free(s);return e;}
    fi->fh=(uint64_t)(uintptr_t)s;
    fi->direct_io=1;fi->keep_cache=0;return 0;
}
static int read_file(const char *path,char *buf,size_t size,off_t off,struct fuse_file_info *fi){
    (void)path;
    struct snapshot *s=(struct snapshot*)(uintptr_t)fi->fh;
    if(!s||off<0)return -EINVAL;
    if((uint64_t)off>=s->len)return 0;
    if(size>s->len-(size_t)off)size=s->len-(size_t)off;
    memcpy(buf,s->bytes+(size_t)off,size);return (int)size;
}
static int release_file(const char *path,struct fuse_file_info *fi){
    (void)path;struct snapshot *s=(struct snapshot*)(uintptr_t)fi->fh;
    if(s){free(s->bytes);free(s);}fi->fh=0;return 0;
}
static void *init_fs(struct fuse_conn_info *conn,struct fuse_config *cfg){
    (void)conn;cfg->entry_timeout=0;cfg->attr_timeout=0;cfg->negative_timeout=0;
    cfg->kernel_cache=0;return NULL;
}
static const struct fuse_operations ops={
    .init=init_fs,.getattr=attributes,.readdir=listing,
    .open=open_file,.read=read_file,.release=release_file
};
int main(int argc,char **argv){
    if(argc!=3){fprintf(stderr,"Usage: mbosfs DATABASE MOUNTPOINT\n");return 2;}
    db=argv[1];
    const char *override=getenv("MBOS_CORE");
    if(override&&*override)core=override;
    struct snapshot probe;int e=collect("fs-list",NULL,&probe);
    if(e){fprintf(stderr,"Cannot open model store (%d)\n",e);return 1;}
    free(probe.bytes);
    char *args[]={argv[0],argv[2],"-s","-o","ro,default_permissions,fsname=MBOS",NULL};
    return fuse_main(5,args,&ops,NULL);
}
